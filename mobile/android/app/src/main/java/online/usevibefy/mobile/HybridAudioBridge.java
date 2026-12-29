package online.usevibefy.mobile;

import android.app.Activity;
import android.content.ComponentName;
import android.net.Uri;
import android.os.Handler;
import android.os.Looper;
import androidx.media3.common.*;
import androidx.media3.session.*;
import com.google.common.util.concurrent.ListenableFuture;
import org.json.*;
import java.util.*;
import java.util.function.Consumer;

@androidx.media3.common.util.UnstableApi
final class HybridAudioBridge {
 private final Activity app;private final Consumer<JSONObject> publish;
 private final Handler handler=new Handler(Looper.getMainLooper());
 private ListenableFuture<MediaController> future;
 private boolean connecting;
 private final ArrayDeque<JSONObject> pending=new ArrayDeque<>();
 private MediaController player;private boolean foreground,connectPlayback,closed,updatingQueue;private long generation;
 private final Runnable clock=()->{if(!closed&&(foreground||connectPlayback)){emit();scheduleClock();}};
 private void scheduleClock(){
  handler.removeCallbacks(clock);
  // Paused speakers still need a native tick for the WebView socket watchdog.
  // Never run the fast foreground clock while paused.
  if(!closed&&player!=null&&(foreground?player.getPlayWhenReady():connectPlayback)){
   handler.postDelayed(clock,foreground?500:10000);
  }
 }
 HybridAudioBridge(Activity app,Consumer<JSONObject> publish){this.app=app;this.publish=publish;
  connect();
 }
 private void connect(){
  if(closed||connecting||player!=null)return;
  connecting=true;
  var request=new MediaController.Builder(app,new SessionToken(app,new ComponentName(app,HybridPlaybackService.class)))
      .setListener(new MediaController.Listener(){
       @Override public void onDisconnected(MediaController previous){
        if(closed||player!=previous)return;
        handler.removeCallbacks(clock);
        player=null;
        if(foreground||connectPlayback||!pending.isEmpty())handler.postDelayed(HybridAudioBridge.this::connect,300);
       }
      }).buildAsync();
  future=request;
  request.addListener(()->{
   if(closed||future!=request)return;
   try{
    MediaController controller=request.get();
    if(controller.getCurrentMediaItem()!=null){attach(controller,null);return;}
    // Do not publish an empty state while a cold service is still reading its last pause.
    var read=PlaybackResume.read(app);
    read.addListener(()->{
     if(closed||future!=request)return;
     PlaybackResume.Restored saved=null;
     try{saved=read.get();}catch(Exception ignored){/* Keep the web fallback for a corrupt file. */}
     attach(controller,saved);
    },app::runOnUiThread);
   }catch(Exception error){connecting=false;failure();}
  },app::runOnUiThread);
 }
 private void attach(MediaController controller,PlaybackResume.Restored saved){
  connecting=false;
  if(!controller.isConnected()){failure();return;}
  player=controller;
  boolean replacing=false;
  for(JSONObject packet:pending){
   String command=packet.optString("command");
   if("clear".equals(command)||"queue".equals(command)&&!packet.optBoolean("preservePlayback"))replacing=true;
  }
  if(saved!=null&&!replacing&&player.getCurrentMediaItem()==null&&
      app.getSharedPreferences("native-audio-preferences",0).getBoolean("remember-queue",true)){
   var media=saved.media;
   player.pause();
   player.setRepeatMode(saved.repeat?Player.REPEAT_MODE_ALL:Player.REPEAT_MODE_OFF);
   player.setMediaItems(media.mediaItems,media.startIndex,media.startPositionMs);
   // Deliberately leave the engine idle until the user actually presses Play.
  }
  player.addListener(new Player.Listener(){
   @Override public void onEvents(Player p,Player.Events events){
    if(player==controller&&!updatingQueue){emit();scheduleClock();}
   }
  });
  while(!pending.isEmpty()&&player!=null&&player.isConnected())command(pending.removeFirst());
  emit();scheduleClock();
 }
 boolean handle(JSONObject packet){if(!"nativeMedia".equals(packet.optString("action")))return false;app.runOnUiThread(()->command(packet));return true;}
 private void command(JSONObject packet){
  if(closed)return;
  if("equalizer".equals(packet.optString("command"))){
   org.json.JSONArray bands=packet.optJSONArray("bands");
   int[] gains=new int[5];
   if(packet.optBoolean("enabled") && bands!=null && bands.length()==5)
    for(int i=0;i<5;i++)gains[i]=Math.max(-12,Math.min(12,bands.optInt(i,0)));
   PlaybackEq.settings=java.util.Arrays.equals(gains,new int[5])?null:gains;
   return;
  }
  if("remember".equals(packet.optString("command"))){
   app.getSharedPreferences("native-audio-preferences",0).edit().putBoolean("remember-queue",packet.optBoolean("enabled",true)).apply();
   return;
  }
  if(player==null||!player.isConnected()){
   player=null;
   if(pending.size()<20)pending.addLast(packet);
   connect();return;
  }
  try{switch(packet.optString("command")){
   case "crossfade":app.getSharedPreferences("native-audio-preferences",0).edit().putInt("crossfade",Math.max(0,Math.min(12,packet.optInt("seconds",0)))).apply();break;
   case "normalize":app.getSharedPreferences("native-audio-preferences",0).edit().putBoolean("normalize",packet.optBoolean("enabled",false)).apply();break;
   case "queue": {
    JSONArray rows=packet.getJSONArray("tracks");if(rows.length()==0||rows.length()>10000)throw new IllegalArgumentException();
    ArrayList<MediaItem> items=new ArrayList<>();
    for(int i=0;i<rows.length();i++){JSONObject row=rows.getJSONObject(i);String id=row.optString("id");String audioId=row.optString("audioId");boolean catalog=OfflineAudio.valid(audioId);if(!NativeMediaPolicy.supported(id)&&!(catalog&&(id.equals("audio:"+audioId)||id.matches("spotify:[A-Za-z0-9]{22}"))))throw new IllegalArgumentException();
     MediaMetadata.Builder metadata=new MediaMetadata.Builder().setTitle(row.optString("title").substring(0,Math.min(300,row.optString("title").length()))).setArtist(row.optString("artist").substring(0,Math.min(300,row.optString("artist").length())));
     metadata.setArtworkUri(PlaybackService.artwork(row.optString("image")));
     if(!catalog && NativeMediaPolicy.youtube(id)){
      JSONArray alternatives=row.optJSONArray("alternatives");
      if(alternatives!=null && alternatives.length()>0){
       android.os.Bundle extras=new android.os.Bundle();
       ArrayList<String> ids=new ArrayList<>(2);
       for(int j=0;j<Math.min(2,alternatives.length());j++){
        String alt=alternatives.optString(j);
        if(NativeMediaPolicy.youtube(alt)&&!id.equals(alt)&&!ids.contains(alt))ids.add(alt);
       }
       extras.putStringArrayList("recordingOptions",ids);
       metadata.setExtras(extras);
      }
     }
     items.add(new MediaItem.Builder().setMediaId(id).setUri(catalog?"vibefy://catalog/"+audioId:NativeMediaPolicy.uri(id)).setMediaMetadata(metadata.build()).build());
    }
    int index=packet.optInt("index");if(index<0||index>=items.size())throw new IllegalArgumentException();
    long position=Math.max(0,Math.min(86400000,packet.optLong("position")));
    boolean paused=packet.optBoolean("paused");
    boolean preserve=packet.optBoolean("preservePlayback");
    MediaItem current=player.getCurrentMediaItem();
    int currentIndex=player.getCurrentMediaItemIndex();
    if(preserve&&(current==null||!current.mediaId.equals(items.get(index).mediaId)
        ||packet.optInt("expectedNativeIndex",currentIndex)!=currentIndex)){
     emit(packet.optLong("generation"));return;
    }
    generation=packet.optLong("generation");
    app.getSharedPreferences("native-audio-preferences",0).edit().putBoolean("auto-next",packet.optBoolean("autoNext",true)).apply();
    updatingQueue=true;
    try {
     player.setShuffleModeEnabled(packet.optBoolean("shuffle"));
     player.setRepeatMode(packet.optBoolean("repeat")?Player.REPEAT_MODE_ALL:Player.REPEAT_MODE_OFF);
     if(preserve){
      // Keep Media3's current item in the timeline while editing either side of it.
      replaceQueueRange(currentIndex+1,player.getMediaItemCount(),items.subList(index+1,items.size()));
      replaceQueueRange(0,currentIndex,items.subList(0,index));
     } else {
      player.setMediaItems(items,index,position);
      player.prepare();
      player.setPlayWhenReady(!paused);
     }
    } finally {updatingQueue=false;}
    scheduleClock();
    break;
   }
   case "play":
    if(player.getCurrentMediaItem()!=null&&player.getPlaybackState()==Player.STATE_IDLE)player.prepare();
    player.play();break;
   case "pause":player.pause();break;
   case "seek":player.seekTo(Math.max(0,Math.min(86400000,packet.optLong("position"))));break;
   case "volume":player.setVolume((float)Math.max(0,Math.min(1,packet.optDouble("value",.8))));break;
   case "modes":player.setShuffleModeEnabled(packet.optBoolean("shuffle"));player.setRepeatMode(packet.optBoolean("repeat")?Player.REPEAT_MODE_ALL:Player.REPEAT_MODE_OFF);break;
   case "next":player.seekToNextMediaItem();break;
   case "previous":player.seekToPrevious();break;
   case "clear":player.clearMediaItems();player.stop();break;
   case "state":break;
   default:return;
  }emit();}catch(Exception error){failure();}
 }
 private void replaceQueueRange(int from,int to,List<MediaItem> replacement){
  if(to-from==replacement.size()){
   int i=0;
   while(i<replacement.size()&&player.getMediaItemAt(from+i).equals(replacement.get(i)))i++;
   if(i==replacement.size())return;
  }
  player.replaceMediaItems(from,to,replacement);
 }
 private void failure(){try{publish.accept(new JSONObject().put("generation",generation).put("error","The native audio player could not load this recording."));}catch(JSONException ignored){}}
 private void emit(){emit(0);}
 private static String quality(androidx.media3.common.Tracks tracks){
  for(androidx.media3.common.Tracks.Group group:tracks.getGroups()){
   if(group.getType()!=androidx.media3.common.C.TRACK_TYPE_AUDIO)continue;
   for(int i=0;i<group.length;i++)if(group.isTrackSelected(i)){
    androidx.media3.common.Format format=group.getTrackFormat(i);
    String type=format.sampleMimeType;
    java.util.List<String> parts=new java.util.ArrayList<>();
    if(type!=null)parts.add(type.replace("audio/","").replace("mp4a-latm","AAC").toUpperCase(java.util.Locale.ROOT));
    if(format.sampleRate>0)parts.add((format.sampleRate/1000f)+" kHz");
    if(format.averageBitrate>0)parts.add(Math.round(format.averageBitrate/1000f)+" kbps");
    return String.join(" · ",parts);
   }
  }
  return "";
 }
 private void emit(long rejected){if(closed||player==null)return;try{MediaItem item=player.getCurrentMediaItem();JSONObject s=new JSONObject().put("generation",generation).put("id",item==null?"":item.mediaId).put("index",player.getCurrentMediaItemIndex()).put("count",player.getMediaItemCount()).put("position",Math.max(0,player.getCurrentPosition())/1000.0).put("duration",Math.max(0,player.getDuration())/1000.0).put("paused",!player.getPlayWhenReady()).put("playing",player.isPlaying()).put("ready",player.getPlaybackState()==Player.STATE_READY).put("ended",player.getPlaybackState()==Player.STATE_ENDED).put("error",player.getPlayerError()==null?JSONObject.NULL:"This recording could not be played.");s.put("quality",quality(player.getCurrentTracks()));if(rejected>0)s.put("queueRejected",rejected);if(item!=null)s.put("title",String.valueOf(item.mediaMetadata.title)).put("artist",String.valueOf(item.mediaMetadata.artist)).put("image",item.mediaMetadata.artworkUri==null?"":item.mediaMetadata.artworkUri.toString());publish.accept(s);}catch(JSONException ignored){}}
 void connectPlayback(boolean value){connectPlayback=value;scheduleClock();}
 void foreground(boolean value){foreground=value;if(value){if(player==null||!player.isConnected()){player=null;connect();}else emit();}scheduleClock();}
 void close(){closed=true;handler.removeCallbacksAndMessages(null);pending.clear();MediaController.releaseFuture(future);}
}
