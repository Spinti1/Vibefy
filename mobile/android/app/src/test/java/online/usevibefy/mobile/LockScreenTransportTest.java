package online.usevibefy.mobile;

import androidx.media3.common.MediaItem;
import androidx.media3.common.Player;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.List;
import org.junit.Test;
import static org.junit.Assert.assertEquals;

public class LockScreenTransportTest {
 private static Player session(List<String> commands, int playbackState, MediaItem current) {
  Player engine = (Player) Proxy.newProxyInstance(Player.class.getClassLoader(), new Class<?>[]{Player.class},
   (proxy, method, args) -> switch (method.getName()) {
    case "getCurrentMediaItem" -> current;
    case "getCurrentMediaItemIndex" -> 6;
    case "getPlaybackState" -> playbackState;
    default -> { commands.add(method.getName()); yield null; }
   });
  return new HybridPlaybackService.SessionPlayer(engine);
 }

 @Test public void lockScreenStopAndPlayKeepTheCurrentItemAndPosition() {
  var commands = new ArrayList<String>();
  Player player = session(commands, Player.STATE_READY, new MediaItem.Builder().setMediaId("current").build());
  player.stop();
  player.play();
  assertEquals(List.of("pause", "play"), commands);
 }

 @Test public void idlePlaybackPreparesTheCurrentItemBeforeResuming() {
  var commands = new ArrayList<String>();
  Player player = session(commands, Player.STATE_IDLE, new MediaItem.Builder().setMediaId("current").build());
  player.play();
  assertEquals(List.of("prepare", "play"), commands);
 }
}
