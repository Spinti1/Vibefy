package online.usevibefy.mobile;

import android.app.PendingIntent;
import android.content.Intent;
import android.net.Uri;
import androidx.media3.common.AudioAttributes;
import androidx.media3.common.C;
import androidx.media3.datasource.DefaultDataSource;
import androidx.media3.datasource.ResolvingDataSource;
import androidx.media3.exoplayer.ExoPlayer;
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory;
import androidx.media3.session.MediaSession;
import androidx.media3.session.MediaSessionService;

/** Audio and queue belong to Android, independently of the WebView lifecycle. */
@androidx.media3.common.util.UnstableApi
public final class HybridPlaybackService extends MediaSessionService {
 private MediaSession session;
 private final java.util.concurrent.ExecutorService preloader = java.util.concurrent.Executors.newSingleThreadExecutor();
 private java.util.concurrent.Future<?> pendingPreload;
 @Override public void onCreate(){
  super.onCreate();NativeAudioResolver resolver=new NativeAudioResolver();
  OfflineAudio offline=new OfflineAudio(this);
  ResolvingDataSource.Factory sources=new ResolvingDataSource.Factory(new DefaultDataSource.Factory(this),spec->{
   Uri uri=spec.uri;String id=uri.getLastPathSegment();
   if("vibefy".equals(uri.getScheme())&&"catalog".equals(uri.getHost())&&OfflineAudio.valid(id)){
    try{return spec.withUri(offline.source(id));}catch(Exception error){throw new java.io.IOException("Catalog audio is unavailable.",error);}
   }
   if("vibefy".equals(uri.getScheme())&&"audio".equals(uri.getHost())&&NativeMediaPolicy.youtube(id)){
    try{return spec.withUri(Uri.parse(resolver.resolve(id)));}catch(Exception error){throw new java.io.IOException("This recording has no available audio stream.",error);}
   }
   if(NativeMediaPolicy.juiceUrl(uri.toString()))return spec;
   throw new java.io.IOException("Unsupported audio source");
  });
  ExoPlayer player=new ExoPlayer.Builder(this)
   .setMediaSourceFactory(new DefaultMediaSourceFactory(sources))
   .setMaxSeekToPreviousPositionMs(Long.MAX_VALUE)
   .build();
  player.setAudioAttributes(new AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MUSIC).build(),true);
  player.addListener(new androidx.media3.common.Player.Listener() {
   private java.util.List<String> prepared = java.util.List.of();
   @Override public void onPlayerError(androidx.media3.common.PlaybackException error) {
    int next = player.getCurrentMediaItemIndex() + 1;
    if (!player.getPlayWhenReady() || player.getPauseAtEndOfMediaItems() || next >= player.getMediaItemCount()) return;
    player.seekToDefaultPosition(next);
    player.prepare();
   }
   @Override public void onEvents(androidx.media3.common.Player p, androidx.media3.common.Player.Events events) {
    boolean newQueue = events.contains(androidx.media3.common.Player.EVENT_MEDIA_ITEM_TRANSITION)
        || events.contains(androidx.media3.common.Player.EVENT_TIMELINE_CHANGED);
    if (!newQueue && !events.contains(androidx.media3.common.Player.EVENT_PLAYBACK_STATE_CHANGED)) return;
    // The active recording gets the extractor and network first.
    if (p.getPlaybackState() != androidx.media3.common.Player.STATE_READY) {
     if (newQueue && pendingPreload != null) {
      pendingPreload.cancel(true);
      prepared = java.util.List.of();
     }
     return;
    }
    java.util.List<String> upcoming = new java.util.ArrayList<>(2);
    int current = p.getCurrentMediaItemIndex();
    for (int i = current + 1; i < Math.min(current + 3, p.getMediaItemCount()); i++) {
     var source = p.getMediaItemAt(i).localConfiguration;
     if (source != null && "vibefy".equals(source.uri.getScheme()) && "audio".equals(source.uri.getHost())) {
      upcoming.add(source.uri.getLastPathSegment());
     }
    }
    if (upcoming.equals(prepared)) return;
    if (pendingPreload != null) pendingPreload.cancel(true);
    prepared = upcoming;
    if (upcoming.isEmpty()) return;
    pendingPreload = preloader.submit(() -> {
     for (String id : upcoming) {
      if (Thread.currentThread().isInterrupted()) return;
      try { resolver.resolve(id); } catch (Exception ignored) { /* Playback can retry when selected. */ }
     }
    });
   }
  });
  player.addListener(new androidx.media3.common.Player.Listener(){@Override public void onEvents(androidx.media3.common.Player p,androidx.media3.common.Player.Events events){boolean pause=!getSharedPreferences("native-audio-preferences",0).getBoolean("auto-next",true);if(player.getPauseAtEndOfMediaItems()!=pause)player.setPauseAtEndOfMediaItems(pause);}});
  player.setHandleAudioBecomingNoisy(true);player.setWakeMode(C.WAKE_MODE_NETWORK);
  PendingIntent open=PendingIntent.getActivity(this,0,new Intent(this,MainActivity.class),PendingIntent.FLAG_IMMUTABLE|PendingIntent.FLAG_UPDATE_CURRENT);
  session=new MediaSession.Builder(this,new SessionPlayer(player)).setSessionActivity(open).build();
 }
 static final class SessionPlayer extends androidx.media3.common.ForwardingPlayer {
   SessionPlayer(androidx.media3.common.Player player) { super(player); }
   @Override public void stop() {
    // A lock-screen Stop should leave the current item and position resumable.
    if (getCurrentMediaItem() == null) super.stop(); else super.pause();
   }
   @Override public void play() {
    if (getCurrentMediaItem() == null) return;
    if (getPlaybackState() == androidx.media3.common.Player.STATE_IDLE) prepare();
    if (getPlaybackState() == androidx.media3.common.Player.STATE_ENDED) {
     seekToDefaultPosition(getCurrentMediaItemIndex());
    }
    super.play();
   }
 }
 @Override public MediaSession onGetSession(MediaSession.ControllerInfo info){return getPackageName().equals(info.getPackageName())||info.isTrusted()?session:null;}
 @Override public void onTaskRemoved(Intent root){if(!isPlaybackOngoing())stopSelf();}
 @Override public void onDestroy(){preloader.shutdownNow();if(session!=null){session.getPlayer().release();session.release();session=null;}super.onDestroy();}
}
