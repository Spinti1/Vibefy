package online.usevibefy.mobile;

import android.content.Context;
import android.content.SharedPreferences;
import android.os.Handler;
import androidx.media3.common.*;
import androidx.media3.session.MediaSession;
import com.google.common.util.concurrent.*;
import java.util.ArrayList;
import java.util.concurrent.Executors;

/** Media3, not the WebView, observes lock-screen changes while JS is suspended. */
@androidx.media3.common.util.UnstableApi
final class PlaybackResume implements Player.Listener {
 // A new service may start while the previous one's last write is queued.
 private static final ListeningExecutorService IO =
     MoreExecutors.listeningDecorator(Executors.newSingleThreadExecutor());
 private final ResumeQueue store;
 private final Handler handler;
 private final Player player;
 private final SharedPreferences preferences;
 private boolean changed;
 private long revision;
 private final Runnable tick=new Runnable() {
  @Override public void run() {
   if (player.isPlaying() && enabled()) {
    checkpoint();
    handler.postDelayed(this,20000);
   }
  }
 };

 PlaybackResume(Context context, Handler handler, Player player) {
  store=new ResumeQueue(context.getNoBackupFilesDir());
  preferences=context.getSharedPreferences("native-audio-preferences",0);
  this.handler=handler;
  this.player=player;
  changed=player.getMediaItemCount()>0;
  player.addListener(this);
 }

 private boolean enabled() { return preferences.getBoolean("remember-queue",true); }

 void preferenceChanged() {
  handler.removeCallbacks(tick);
  changed=true;
  if (!enabled()) forget();
  else if (player.getCurrentMediaItem()!=null) {
   checkpoint();
   if (player.isPlaying()) handler.postDelayed(tick,20000);
  }
 }

 private void forget() {
  revision=0;
  IO.execute(()->{
   try { store.clear(); }
   catch (java.io.IOException e) { android.util.Log.w("PlaybackResume","Cannot clear playback checkpoint"); }
  });
 }

 @Override public void onTimelineChanged(Timeline timeline,int reason) {
  if (reason==Player.TIMELINE_CHANGE_REASON_PLAYLIST_CHANGED) changed=true;
 }

 @Override public void onEvents(Player p,Player.Events events) {
  if (!enabled()) return;
  if (events.contains(Player.EVENT_IS_PLAYING_CHANGED)) {
   handler.removeCallbacks(tick);
   if (p.isPlaying()) handler.postDelayed(tick,20000);
  }
  if (changed || events.containsAny(Player.EVENT_POSITION_DISCONTINUITY,Player.EVENT_MEDIA_ITEM_TRANSITION,
      Player.EVENT_PLAY_WHEN_READY_CHANGED,Player.EVENT_IS_PLAYING_CHANGED,Player.EVENT_REPEAT_MODE_CHANGED)) {
   if (changed && p.getMediaItemCount()==0) {
    changed=false;
    forget();
   } else checkpoint();
  }
 }

 private void checkpoint() {
  var item=player.getCurrentMediaItem();
  if (item==null || !enabled()) return;
  int index=player.getCurrentMediaItemIndex();
  long position=player.getCurrentPosition();
  boolean repeat=player.getRepeatMode()==Player.REPEAT_MODE_ALL;
  // A Timeline is immutable. Walk it only after playlist edits and only off the main thread.
  Timeline timeline=changed ? player.getCurrentTimeline() : null;
  if (changed) revision=java.util.concurrent.ThreadLocalRandom.current().nextLong();
  changed=false;
  long version=revision;
  IO.execute(()->{
   try {
    if (timeline!=null) {
     var tracks=new ArrayList<ResumeQueue.Track>(timeline.getWindowCount());
     var window=new Timeline.Window();
     for (int i=0;i<timeline.getWindowCount();i++) {
      MediaItem entry=timeline.getWindow(i,window).mediaItem;
      var metadata=entry.mediaMetadata;
      var uri=entry.localConfiguration==null?null:entry.localConfiguration.uri;
      String audioId=uri!=null && "catalog".equals(uri.getHost()) ? uri.getLastPathSegment() : "";
      tracks.add(new ResumeQueue.Track(entry.mediaId,audioId,
          metadata.title==null?"":metadata.title.toString(),
          metadata.artist==null?"":metadata.artist.toString(),
          metadata.artworkUri==null?"":metadata.artworkUri.toString()));
     }
     store.writeQueue(version,tracks);
    }
    store.save(version,index,item.mediaId,position,repeat);
   } catch (java.io.IOException | RuntimeException e) {
    android.util.Log.w("PlaybackResume","Cannot save playback checkpoint");
   }
  });
 }

 static final class Restored {
  final MediaSession.MediaItemsWithStartPosition media;
  final boolean repeat;
  Restored(ResumeQueue.Snapshot saved) {
   var items=new ArrayList<MediaItem>(saved.queue.size());
   for (var t:saved.queue) {
    items.add(new MediaItem.Builder().setMediaId(t.id).setUri(t.uri())
        .setMediaMetadata(new MediaMetadata.Builder().setTitle(t.title).setArtist(t.artist)
            .setIsBrowsable(false).setIsPlayable(true).setArtworkUri(PlaybackService.artwork(t.image)).build()).build());
   }
   media=new MediaSession.MediaItemsWithStartPosition(items,saved.index,saved.position);
   repeat=saved.repeat;
  }
 }

 static ListenableFuture<Restored> read(Context context) {
  var app=context.getApplicationContext();
  return IO.submit(()->{
   if (!app.getSharedPreferences("native-audio-preferences",0).getBoolean("remember-queue",true)) return null;
   var saved=new ResumeQueue(app.getNoBackupFilesDir()).read();
   return saved==null?null:new Restored(saved);
  });
 }

 ListenableFuture<MediaSession.MediaItemsWithStartPosition> resume(Context context) {
  return Futures.transform(read(context),saved->{
   if (saved==null || !enabled()) throw new UnsupportedOperationException("No saved playback");
   return saved.media;
  },MoreExecutors.directExecutor());
 }

 void release() {
  handler.removeCallbacks(tick);
  checkpoint();
  player.removeListener(this);
 }
}
