package online.usevibefy.mobile;

import android.app.PendingIntent;
import android.content.Intent;
import android.net.Uri;
import androidx.media3.common.AudioAttributes;
import androidx.media3.common.C;
import androidx.media3.common.Player;
import androidx.media3.datasource.DefaultDataSource;
import androidx.media3.datasource.ResolvingDataSource;
import androidx.media3.exoplayer.ExoPlayer;
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory;
import androidx.media3.session.MediaSession;
import androidx.media3.session.MediaLibraryService;
import com.google.common.util.concurrent.ListenableFuture;

/** Audio and queue belong to Android, independently of the WebView lifecycle. */
@androidx.media3.common.util.UnstableApi
public final class HybridPlaybackService extends MediaLibraryService {
 private MediaLibrarySession session;
 private PlaybackResume resume;
 private ResumePrompt resumePrompt;
 private final android.os.Handler health = new android.os.Handler(android.os.Looper.getMainLooper());
 private final PlaybackLevel level = new PlaybackLevel();
 private PlaybackCrossfade fade;
 private final android.content.SharedPreferences.OnSharedPreferenceChangeListener preferenceChanged =
     (prefs,key) -> {
         level.enabled = prefs.getBoolean("normalize",false);
         if (resume != null && "remember-queue".equals(key)) resume.preferenceChanged();
         if (fade != null && ("crossfade".equals(key) || "auto-next".equals(key)))
             fade.configure(prefs.getBoolean("auto-next",true) ? prefs.getInt("crossfade",0) : 0);
     };
 private final java.util.concurrent.ExecutorService preloader = java.util.concurrent.Executors.newSingleThreadExecutor();
 private java.util.concurrent.Future<?> pendingPreload;
 @Override public void onCreate(){
  super.onCreate();
  // Retain Media3's bounded foreground grace period on pause. Also expose Play
  // for a restored, unprepared queue without opening the stream until requested.
  setShowNotificationForIdlePlayer(SHOW_NOTIFICATION_FOR_IDLE_PLAYER_ALWAYS);
  NativeAudioResolver resolver=new NativeAudioResolver();
  OfflineAudio offline=new OfflineAudio(this);
  ResolvingDataSource.Factory sources=new ResolvingDataSource.Factory(new DefaultDataSource.Factory(this),spec->{
   Uri uri=spec.uri;String id=uri.getLastPathSegment();
   if("vibefy".equals(uri.getScheme())&&"catalog".equals(uri.getHost())&&OfflineAudio.valid(id)){
    try{return spec.withUri(offline.source(id));}catch(Exception error){throw new java.io.IOException("Catalog audio is unavailable.",error);}
   }
   if("vibefy".equals(uri.getScheme())&&"audio".equals(uri.getHost())&&NativeMediaPolicy.youtube(id)){
    try{
     long start=android.os.SystemClock.elapsedRealtime();
     Uri stream=Uri.parse(resolver.resolve(id));
     android.util.Log.d("VibefyTiming","resolve_ms="+(android.os.SystemClock.elapsedRealtime()-start));
     return spec.withUri(stream);
    }catch(Exception error){throw new java.io.IOException("This recording has no available audio stream.",error);}
   }
   if(NativeMediaPolicy.juiceUrl(uri.toString()))return spec;
   throw new java.io.IOException("Unsupported audio source");
  });
  var prefs=getSharedPreferences("native-audio-preferences",0);
  level.enabled=prefs.getBoolean("normalize",false);
  prefs.registerOnSharedPreferenceChangeListener(preferenceChanged);
  var renderers = PlaybackLevel.renderers(this, level);
  ExoPlayer player=new ExoPlayer.Builder(this,renderers)
   // Start with a smaller audio lead, retaining Media3's full recovery buffer after stalls.
   .setLoadControl(new androidx.media3.exoplayer.DefaultLoadControl.Builder()
       .setBufferDurationsMs(androidx.media3.exoplayer.DefaultLoadControl.DEFAULT_MIN_BUFFER_MS,
           androidx.media3.exoplayer.DefaultLoadControl.DEFAULT_MAX_BUFFER_MS, 1200,
           androidx.media3.exoplayer.DefaultLoadControl.DEFAULT_BUFFER_FOR_PLAYBACK_AFTER_REBUFFER_MS)
       .build())
   .setMediaSourceFactory(new DefaultMediaSourceFactory(sources))
   .setMaxSeekToPreviousPositionMs(Long.MAX_VALUE)
   .build();
  player.setAudioAttributes(new AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MUSIC).build(),true);
  player.addListener(new androidx.media3.common.Player.Listener() {
   private boolean retried;
   private long previous = -1;
   private int stuck;
   private long startMs;
   @Override public void onIsPlayingChanged(boolean playing){
    if(playing && startMs>0){
     android.util.Log.d("VibefyTiming","ready_ms="+(android.os.SystemClock.elapsedRealtime()-startMs));
     startMs=0;
    }
   }
   @Override public void onPlayWhenReadyChanged(boolean ready,int reason){
    if (!ready) startMs=0;
    else if (!player.isPlaying() && startMs==0) startMs=android.os.SystemClock.elapsedRealtime();
   }
   private boolean alternate(boolean silence){
    var item=player.getCurrentMediaItem();
    if(item==null || item.localConfiguration==null || item.mediaMetadata.extras==null ||
       !player.getPlayWhenReady() || player.isPlayingAd() ||
       player.getPlaybackSuppressionReason()!=Player.PLAYBACK_SUPPRESSION_REASON_NONE)return false;
    Uri uri=item.localConfiguration.uri;
    if(!"audio".equals(uri.getHost())||!"vibefy".equals(uri.getScheme()))return false;
    String next=NativeMediaPolicy.nextRecording(item.mediaId,uri.getLastPathSegment(),
        item.mediaMetadata.extras.getStringArrayList("recordingOptions"));
    if(next==null)return false;
    int slot=player.getCurrentMediaItemIndex();
    long at=player.getCurrentPosition();
    // Preserve logical mediaId so the WebView, queue and notification keep the same slot.
    player.stop();
    player.replaceMediaItem(slot,item.buildUpon().setUri(NativeMediaPolicy.uri(next)).build());
    player.seekTo(slot,silence?Math.max(0,at-30000):at);
    player.prepare();
    return true;
   }
   private boolean retry() {
    var item = player.getCurrentMediaItem();
    if (retried || item == null || !player.getPlayWhenReady() || player.isPlayingAd()
        || player.getPlaybackSuppressionReason() != Player.PLAYBACK_SUPPRESSION_REASON_NONE || item.localConfiguration == null
        || !"audio".equals(item.localConfiguration.uri.getHost())) return false;
    retried = true;
    resolver.invalidate(item.localConfiguration.uri.getLastPathSegment());
    long at = player.getCurrentPosition();
    player.stop();
    player.seekTo(at);
    player.prepare();
    return true;
   }
   private final Runnable monitor = new Runnable() {
    @Override public void run() {
     if (!player.getPlayWhenReady() || player.getPlaybackSuppressionReason() != Player.PLAYBACK_SUPPRESSION_REASON_NONE ||
         player.getPlaybackState()==androidx.media3.common.Player.STATE_ENDED ||
         player.getPlaybackState()==androidx.media3.common.Player.STATE_IDLE) return;
     long at = player.getCurrentPosition();
     stuck = previous == at ? stuck+1 : 0;
     previous = at;
     boolean silent = player.isPlaying() && level.silent && player.getDuration()-at > 15000;
     if (stuck >= 10 || silent) {
      if ((silent && alternate(true)) || retry() || alternate(false)) return;
      if (!player.getPauseAtEndOfMediaItems() && player.hasNextMediaItem()) {
       player.seekToNextMediaItem();
       player.prepare();
       return;
      }
      player.pause();
      return;
     }
     health.postDelayed(this,2000);
    }
   };
   @Override public void onMediaItemTransition(androidx.media3.common.MediaItem item,int reason) {
    startMs=player.getPlayWhenReady()?android.os.SystemClock.elapsedRealtime():0;
    retried=false;
    previous=-1;
    stuck=0;
   }
   private java.util.List<String> prepared = java.util.List.of();
   @Override public void onPlayerError(androidx.media3.common.PlaybackException error) {
    // A buffered HTTP request may expire while locked. The next explicit Play
    // should open a fresh source at the paused position, never skip this item.
    if (!player.getPlayWhenReady()) {
     var paused=player.getCurrentMediaItem();
     if (paused!=null && NativeMediaPolicy.youtube(paused.mediaId)) resolver.invalidate(paused.localConfiguration!=null && "audio".equals(paused.localConfiguration.uri.getHost())?paused.localConfiguration.uri.getLastPathSegment():paused.mediaId);
     return;
    }
    if (error.errorCode >= 2000 && error.errorCode < 3000 && retry()) return;
    if (alternate(false)) return;
    int next = player.getCurrentMediaItemIndex() + 1;
    if (player.getPauseAtEndOfMediaItems() || next >= player.getMediaItemCount()) {
     player.pause();
     return;
    }
    player.seekToDefaultPosition(next);
    player.prepare();
   }
   @Override public void onEvents(androidx.media3.common.Player p, androidx.media3.common.Player.Events events) {
    if (events.containsAny(androidx.media3.common.Player.EVENT_PLAYBACK_STATE_CHANGED,
        androidx.media3.common.Player.EVENT_PLAY_WHEN_READY_CHANGED,
        androidx.media3.common.Player.EVENT_PLAYBACK_SUPPRESSION_REASON_CHANGED,
        androidx.media3.common.Player.EVENT_POSITION_DISCONTINUITY)) {
     if (!p.getPlayWhenReady()) retried=false;
     health.removeCallbacks(monitor);
     stuck=0;
     previous=-1;
     if(p.getPlayWhenReady())health.postDelayed(monitor,2000);
    }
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
    int ahead=2;
    android.net.ConnectivityManager net=getSystemService(android.net.ConnectivityManager.class);
    if(net!=null && !net.isActiveNetworkMetered() && p.getDuration()-p.getCurrentPosition()>90000) ahead=3;
    if(net!=null && net.isActiveNetworkMetered() && net.getRestrictBackgroundStatus()==android.net.ConnectivityManager.RESTRICT_BACKGROUND_STATUS_ENABLED) ahead=0;
    java.util.List<String> upcoming = new java.util.ArrayList<>(ahead);
    int current = p.getCurrentMediaItemIndex();
    for (int i = current + 1; i < Math.min(current + 1 + ahead, p.getMediaItemCount()); i++) {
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
  fade = new PlaybackCrossfade(this, health, player, sources, level);
  fade.configure(prefs.getBoolean("auto-next",true) ? prefs.getInt("crossfade",0) : 0);
  player.setHandleAudioBecomingNoisy(true);player.setWakeMode(C.WAKE_MODE_NETWORK);
  PendingIntent open=PendingIntent.getActivity(this,0,new Intent(this,MainActivity.class),PendingIntent.FLAG_IMMUTABLE|PendingIntent.FLAG_UPDATE_CURRENT);
  resume=new PlaybackResume(this,health,player);
  resumePrompt=new ResumePrompt(this,player);
  setListener(resumePrompt);
  session=new MediaLibrarySession.Builder(this,new SessionPlayer(player),new MediaLibrarySession.Callback() {
   @Override public MediaSession.ConnectionResult onConnect(MediaSession mediaSession,MediaSession.ControllerInfo caller) {
    if (knownController(caller.getUid(),android.os.Process.myUid(),caller.isTrusted()))
     return MediaLibrarySession.Callback.super.onConnect(mediaSession,caller);
    // Older Android versions cannot identify every hardware transport controller.
    // Grant no browsing, metadata access or queue editing to an anonymous remote.
    if (legacyLookup(caller.getPackageName(),caller.getUid(),caller.getControllerVersion()))
     return MediaSession.ConnectionResult.accept(androidx.media3.session.SessionCommands.EMPTY,
         new Player.Commands.Builder().addAll(Player.COMMAND_PLAY_PAUSE,Player.COMMAND_STOP,
             Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM,Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM,
             Player.COMMAND_SEEK_IN_CURRENT_MEDIA_ITEM).build());
    return MediaSession.ConnectionResult.reject();
   }
   @Override public ListenableFuture<MediaSession.MediaItemsWithStartPosition> onPlaybackResumption(
       MediaSession session, MediaSession.ControllerInfo controller) {
    return resume.resume(HybridPlaybackService.this);
   }
  }).setSessionActivity(open).build();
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
 static boolean knownController(int uid,int appUid,boolean trusted) {
  return trusted || (uid>=0 && uid==appUid);
 }
 static boolean legacyLookup(String name,int uid,int version) {
  // Media3 creates this placeholder for a cold MEDIA_BUTTON or a platform
  // MediaBrowser bind before it knows the real controller. It is never trusted.
  return uid==-1 && version==MediaSession.ControllerInfo.LEGACY_CONTROLLER_VERSION
      && MediaSession.ControllerInfo.LEGACY_CONTROLLER_PACKAGE_NAME.equals(name);
 }
 @Override public MediaLibrarySession onGetSession(MediaSession.ControllerInfo info) {
  return knownController(info.getUid(),android.os.Process.myUid(),info.isTrusted())
      || legacyLookup(info.getPackageName(),info.getUid(),info.getControllerVersion()) ? session : null;
 }
 @Override public void onTaskRemoved(Intent root){if(!isPlaybackOngoing())stopSelf();}
 @Override public void onDestroy(){if(resumePrompt!=null)resumePrompt.close();if(resume!=null)resume.release();if(fade!=null)fade.release();health.removeCallbacksAndMessages(null);getSharedPreferences("native-audio-preferences",0).unregisterOnSharedPreferenceChangeListener(preferenceChanged);preloader.shutdownNow();if(session!=null){session.getPlayer().release();session.release();session=null;}super.onDestroy();}
}
