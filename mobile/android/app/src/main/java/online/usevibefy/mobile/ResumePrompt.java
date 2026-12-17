package online.usevibefy.mobile;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.os.Build;
import android.view.KeyEvent;
import androidx.media3.common.Player;
import androidx.media3.session.MediaSessionService;

/** On Android 12/12L a background Play can be rejected before reaching the player. */
@androidx.media3.common.util.UnstableApi
final class ResumePrompt implements MediaSessionService.Listener, Player.Listener {
 private static final String CHANNEL="playback-resume";
 private static final int ID=31034;
 private final Context context;
 private final Player player;
 private final NotificationManager notifications;
 private boolean visible;

 ResumePrompt(Context context, Player player) {
  this.context=context;
  this.player=player;
  notifications=context.getSystemService(NotificationManager.class);
  player.addListener(this);
 }

 static boolean shouldOffer(int sdk,boolean hasTrack,boolean playing) {
  return (sdk==31 || sdk==32) && hasTrack && !playing;
 }

 @Override public void onForegroundServiceStartNotAllowedException() {
  if (!shouldOffer(Build.VERSION.SDK_INT,player.getCurrentMediaItem()!=null,player.isPlaying())
      || notifications==null || !notifications.areNotificationsEnabled()) return;
  // A fresh user tap is required. Never retry by timer or toggle a playing track.
  var intent=new Intent(Intent.ACTION_MEDIA_BUTTON).setClass(context,HybridPlaybackService.class)
      .putExtra(Intent.EXTRA_KEY_EVENT,new KeyEvent(KeyEvent.ACTION_DOWN,KeyEvent.KEYCODE_MEDIA_PLAY));
  var tap=PendingIntent.getForegroundService(context,ID,intent,
      PendingIntent.FLAG_UPDATE_CURRENT|PendingIntent.FLAG_IMMUTABLE);
  notifications.createNotificationChannel(new NotificationChannel(CHANNEL,"Resume playback",
      NotificationManager.IMPORTANCE_LOW));
  var notification=new Notification.Builder(context,CHANNEL)
      .setSmallIcon(android.R.drawable.ic_media_play)
      .setContentTitle("Tap to resume Vibefy")
      .setContentText("Android paused background playback.")
      .setContentIntent(tap).setOnlyAlertOnce(true).setAutoCancel(true)
      .setTimeoutAfter(90000).setVisibility(Notification.VISIBILITY_PUBLIC).build();
  postOnAndroid12(notification);
 }

 // The manifest lint checks notify() without considering the SDK guard. Android
 // 12/12L predates POST_NOTIFICATIONS. Keep the guard next to this call only.
 @android.annotation.SuppressLint("NotificationPermission")
 private void postOnAndroid12(Notification notification) {
  if (Build.VERSION.SDK_INT!=31 && Build.VERSION.SDK_INT!=32) return;
  try {
   notifications.notify(ID,notification);
   visible=true;
  } catch (SecurityException ignored) { /* Notification access may have changed. */ }
 }

 @Override public void onEvents(Player p,Player.Events events) {
  if (visible && (p.isPlaying() || events.contains(Player.EVENT_MEDIA_ITEM_TRANSITION))) dismiss();
 }
 private void dismiss() {
  if (visible) notifications.cancel(ID);
  visible=false;
 }
 void close() {
  player.removeListener(this);
  dismiss();
 }
}
