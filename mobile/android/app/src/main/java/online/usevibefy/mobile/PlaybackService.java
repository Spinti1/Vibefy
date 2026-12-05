package online.usevibefy.mobile;
import androidx.media3.exoplayer.ExoPlayer;
import androidx.media3.session.MediaSession;
import androidx.media3.session.MediaSessionService;
import androidx.media3.common.AudioAttributes;
import androidx.media3.common.C;
import androidx.media3.common.Player;
import android.content.SharedPreferences;

@androidx.media3.common.util.UnstableApi
public final class PlaybackService extends MediaSessionService {
 private MediaSession session;
 private final android.os.Handler handler=new android.os.Handler(android.os.Looper.getMainLooper());
 private long queueRevision;
 private boolean queueChanged;
 private final Runnable checkpoint=new Runnable(){
  public void run(){
   if(session==null||!session.getPlayer().isPlaying())return;
   save();
   handler.postDelayed(this,5000);
  }
 };
 private void save(){
  if(session==null)return;
  Player player=session.getPlayer();
  if(queueChanged){
   org.json.JSONArray queue=new org.json.JSONArray();
   try {
    for(int i=0;i<Math.min(1000,player.getMediaItemCount());i++){
     androidx.media3.common.MediaItem item=player.getMediaItemAt(i);
     queue.put(new org.json.JSONObject().put("id",item.mediaId).put("title",item.mediaMetadata.title)
       .put("artist",item.mediaMetadata.artist).put("image",item.mediaMetadata.artworkUri==null?"":item.mediaMetadata.artworkUri.toString()));
    }
   }catch(org.json.JSONException ignored){return;}
   queueRevision++;
   position(getSharedPreferences("native-playback",0).edit(),player)
     .putLong("revision",queueRevision).putString("queue",queue.toString()).apply();
   queueChanged=false;
  }
  position(getSharedPreferences("native-playback-position",0).edit(),player).putLong("revision",queueRevision).apply();
 }
 private static SharedPreferences.Editor position(SharedPreferences.Editor edit,Player player){
  return edit.putInt("index",player.getCurrentMediaItemIndex()).putLong("position",player.getCurrentPosition())
    .putBoolean("shuffle",player.getShuffleModeEnabled()).putInt("repeat",player.getRepeatMode());
 }
 static android.net.Uri artwork(String value){
  if(value.length()>2000)return null;
  android.net.Uri uri=android.net.Uri.parse(value);
  String host=uri.getHost();
  if(!"https".equals(uri.getScheme())||host==null||uri.getUserInfo()!=null||uri.getPort()!=-1)return null;
  return host.equals("i.scdn.co")||host.equals("i.ytimg.com")||host.equals("api.juicevault.xyz")
   ||host.equals("googleusercontent.com")||host.endsWith(".googleusercontent.com")
   ||host.equals("ggpht.com")||host.endsWith(".ggpht.com")?uri:null;
 }
 private void restore(ExoPlayer player){
  android.content.SharedPreferences prefs=getSharedPreferences("native-playback",0);
  queueRevision=prefs.getLong("revision",0);
  SharedPreferences playback=getSharedPreferences("native-playback-position",0);
  if(playback.getLong("revision",-1)!=queueRevision)playback=prefs;
  try {org.json.JSONArray queue=new org.json.JSONArray(prefs.getString("queue","[]"));java.util.ArrayList<androidx.media3.common.MediaItem> items=new java.util.ArrayList<>();
   for(int i=0;i<Math.min(1000,queue.length());i++){org.json.JSONObject song=queue.getJSONObject(i);String id=song.optString("id"),uri;
    if(id.matches("jv:[0-9a-fA-F-]{36}"))uri="https://api.juicevault.xyz/music/stream/"+id.substring(3);else if(id.matches("[A-Za-z0-9_-]{11}"))uri=Library.API+"/api/audio/"+id;else continue;
    items.add(new androidx.media3.common.MediaItem.Builder().setMediaId(id).setUri(uri).setMediaMetadata(new androidx.media3.common.MediaMetadata.Builder().setTitle(song.optString("title")).setArtist(song.optString("artist")).setArtworkUri(artwork(song.optString("image"))).build()).build());
   }
   if(!items.isEmpty())player.setMediaItems(items,Math.max(0,Math.min(items.size()-1,playback.getInt("index",0))),Math.max(0,playback.getLong("position",0)));
   player.setShuffleModeEnabled(playback.getBoolean("shuffle",false));int repeat=playback.getInt("repeat",0);player.setRepeatMode(repeat==1?Player.REPEAT_MODE_ONE:repeat==2?Player.REPEAT_MODE_ALL:Player.REPEAT_MODE_OFF);
  }catch(Exception ignored){}
 }

 @Override public void onCreate(){
  super.onCreate();
  ExoPlayer player=new ExoPlayer.Builder(this).build();
  player.setAudioAttributes(new AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MUSIC).build(),true);
  player.setHandleAudioBecomingNoisy(true);
  restore(player);
  session=new MediaSession.Builder(this,player).build();
  player.addListener(new Player.Listener(){
   @Override public void onTimelineChanged(androidx.media3.common.Timeline timeline,int reason){
    if(reason==Player.TIMELINE_CHANGE_REASON_PLAYLIST_CHANGED)queueChanged=true;
   }
   @Override public void onEvents(Player p,Player.Events events){
    if(events.contains(Player.EVENT_IS_PLAYING_CHANGED)){
     handler.removeCallbacks(checkpoint);
     if(p.isPlaying())handler.postDelayed(checkpoint,5000);
    }
    if(queueChanged||events.containsAny(Player.EVENT_IS_PLAYING_CHANGED,Player.EVENT_POSITION_DISCONTINUITY,
      Player.EVENT_SHUFFLE_MODE_ENABLED_CHANGED,Player.EVENT_REPEAT_MODE_CHANGED))save();
   }
  });
 }
 @Override public MediaSession onGetSession(MediaSession.ControllerInfo controller){return getPackageName().equals(controller.getPackageName())||controller.isTrusted()?session:null;}
 @Override public void onDestroy(){handler.removeCallbacks(checkpoint);save();if(session!=null){session.getPlayer().release();session.release();session=null;}super.onDestroy();}
}
