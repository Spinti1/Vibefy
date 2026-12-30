package online.usevibefy.mobile;

import android.content.Context;
import android.os.Handler;
import androidx.media3.common.MediaItem;
import androidx.media3.common.Player;
import androidx.media3.datasource.DataSource;
import androidx.media3.exoplayer.ExoPlayer;
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory;

/** One transient decoder, no second MediaSession or audio focus owner. */
@androidx.media3.common.util.UnstableApi
final class PlaybackCrossfade implements Player.Listener {
    private final Context app;
    private final Handler handler;
    private final ExoPlayer main;
    private final DataSource.Factory sources;
    private final Runnable tick = this::update;
    private final PlaybackLevel level;
    private PlaybackLevel incomingLevel;
    private ExoPlayer incoming;
    private MediaItem target;
    private int seconds;
    private boolean failed, bridging;
    private long bridgeDeadline, readyAt;
    private final Runnable handoff = this::finishHandoff;
    private float base, applied;

    PlaybackCrossfade(Context app, Handler handler, ExoPlayer main, DataSource.Factory sources, PlaybackLevel level) {
        this.level = level;
        this.app = app;
        this.handler = handler;
        this.main = main;
        this.sources = sources;
        main.addListener(this);
    }

    void configure(int value) {
        seconds = Math.max(0, Math.min(12, value));
        failed = false;
        cancel();
        schedule(0);
    }

    private void schedule(long ms) {
        handler.removeCallbacks(tick);
        if (seconds > 0 && main.isPlaying() && !failed) handler.postDelayed(tick, ms);
    }

    // The main player buffers after seeking past the already audible intro.
    // Keep that intro running until the main audio clock actually moves.
    private void finishHandoff() {
        if (!bridging) return;
        long now = android.os.SystemClock.elapsedRealtime();
        if (now >= bridgeDeadline || !main.getPlayWhenReady()
                || main.getPlayerError() != null || !incoming.isPlaying()
                || !target.equals(main.getCurrentMediaItem())) {
            cancel();
            schedule(0);
            return;
        }
        if (main.isPlaying() && main.getCurrentPosition() > bridgePosition) {
            if (readyAt == 0) readyAt = now;
            float fraction = Math.min(1f, (now - readyAt) / 64f);
            if (main.getVolume() != applied) base = main.getVolume();
            main.setVolume(applied = base * fraction);
            incoming.setVolume(base * (1 - fraction));
            if (fraction >= 1) {
                cancel();
                schedule(0);
                return;
            }
        }
        handler.postDelayed(handoff, 16);
    }

    private long bridgePosition;

    private void cancel() {
        bridging = false;
        handler.removeCallbacks(handoff);
        handler.removeCallbacks(tick);
        if (incoming == null) return;
        ExoPlayer other = incoming;
        incoming = null;
        incomingLevel = null;
        target = null;
        other.setVolume(0);
        other.release();
        if (main.getVolume() == applied) main.setVolume(base);
    }

    static float gain(long remaining, long window) {
        if (window <= 0) return 0;
        float p = Math.max(0f, Math.min(1f, 1f - (float) remaining / window));
        return p * p * (3 - 2 * p);
    }

    private void update() {
        if (bridging) return;
        int next = main.getNextMediaItemIndex();
        long length = main.getDuration();
        long window = Math.min(seconds * 1000L, length / 3);
        if (window <= 0 || !main.isPlaying() || next < 0 || main.getPauseAtEndOfMediaItems()
                || main.getRepeatMode() == Player.REPEAT_MODE_ONE || next == main.getCurrentMediaItemIndex()) {
            cancel();
            return;
        }
        long left = length - main.getCurrentPosition();
        MediaItem item = main.getMediaItemAt(next);
        if (!item.equals(target) || left > window + 3000) cancel();
        if (left > window + 3000) {
            schedule(left - window - 3000);
            return;
        }
        if (incoming == null) {
            if (left < 500) return;
            target = item;
            base = applied = main.getVolume();
            incomingLevel = new PlaybackLevel(true);
            incomingLevel.enabled = level.enabled;
            incoming = new ExoPlayer.Builder(app, PlaybackLevel.renderers(app, incomingLevel))
                .setMediaSourceFactory(new DefaultMediaSourceFactory(sources)).build();
            incoming.setAudioAttributes(main.getAudioAttributes(), false);
            incoming.setVolume(0);
            incoming.setMediaItem(item);
            incoming.prepare();
        }
        if (incoming.getPlayerError() != null || incoming.getPlaybackState() == Player.STATE_ENDED
                || (incoming.getDuration() > 0 && incoming.getDuration() <= window)) {
            failed = true;
            cancel();
            return;
        }
        incomingLevel.enabled = level.enabled;
        if (main.getVolume() != applied) base = applied = main.getVolume();
        if (left <= window && incoming.getPlaybackState() == Player.STATE_READY) {
            if (!incoming.getPlayWhenReady()) incoming.play();
            float mix = gain(left, Math.min(window, left + incoming.getCurrentPosition()));
            incoming.setVolume(base * (float) Math.sqrt(mix));
            main.setVolume(applied = base * (float) Math.sqrt(1 - mix));
        } else if (incoming.getPlayWhenReady()) {
            // A stalled second stream must not silence the current one.
            failed = true;
            cancel();
            return;
        }
        schedule(left > window ? Math.min(200, left - window) : 40);
    }

    @Override public void onMediaItemTransition(MediaItem item, int reason) {
        long offset = !bridging && incoming != null && incoming.isPlaying() && target.equals(item)
                && reason == Player.MEDIA_ITEM_TRANSITION_REASON_AUTO ? incoming.getCurrentPosition() : 0;
        failed = false;
        if (offset > 0 && main.getPlayWhenReady()) {
            handler.removeCallbacks(tick);
            bridging = true;
            readyAt = 0;
            bridgePosition = offset;
            bridgeDeadline = android.os.SystemClock.elapsedRealtime() + 1200;
            main.setVolume(applied = 0);
            incoming.setVolume(base);
            level.continueFrom(incomingLevel);
            main.seekTo(offset);
            handler.postDelayed(handoff, 16);
            return;
        }
        cancel();
        schedule(0);
    }

    @Override public void onPositionDiscontinuity(Player.PositionInfo from, Player.PositionInfo to, int reason) {
        if (bridging && reason == Player.DISCONTINUITY_REASON_SEEK
                && to.positionMs == bridgePosition) return;
        if (reason != Player.DISCONTINUITY_REASON_AUTO_TRANSITION) {
            cancel();
            failed = false;
            schedule(0);
        }
    }

    @Override public void onEvents(Player p, Player.Events events) {
        if (bridging && p.getPlayWhenReady() && p.getPlayerError() == null
                && p.getPlaybackSuppressionReason() == Player.PLAYBACK_SUPPRESSION_REASON_NONE) return;
        if (!p.isPlaying()) cancel();
        else if (events.containsAny(Player.EVENT_IS_PLAYING_CHANGED, Player.EVENT_TIMELINE_CHANGED,
                Player.EVENT_SHUFFLE_MODE_ENABLED_CHANGED, Player.EVENT_REPEAT_MODE_CHANGED)) schedule(0);
    }

    void release() {
        main.removeListener(this);
        cancel();
    }
}
