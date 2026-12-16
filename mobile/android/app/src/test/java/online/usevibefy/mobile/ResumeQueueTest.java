package online.usevibefy.mobile;

import java.io.IOException;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.List;
import org.junit.Rule;
import org.junit.Test;
import org.junit.rules.TemporaryFolder;
import static org.junit.Assert.*;

public class ResumeQueueTest {
 @Rule public TemporaryFolder folder=new TemporaryFolder();
 private ResumeQueue reopen(){return new ResumeQueue(folder.getRoot());}
 private static ResumeQueue.Track song(String id){
  return new ResumeQueue.Track(id,"","Title","Artist","https://i.ytimg.com/vi/"+id+"/default.jpg");
 }

 @Test public void resumeAfterBackgroundAdvancesAndLongPauseUsesLastOccurrence() throws Exception {
  var before=reopen();
  var first=song("abcdefghijk");
  var order=List.of(first,song("bcdefghijkl"),song("cdefghijklm"),first,song("defghijklmn"));
  before.writeQueue(42,order);
  before.save(42,0,first.id,1000,false);
  before.save(42,2,order.get(2).id,20000,false);
  before.save(42,3,first.id,131456,true);
  var after=reopen().read();
  assertEquals(3,after.index);
  assertEquals(131456,after.position);
  assertTrue(after.repeat);
  assertEquals(order.get(4).id,after.queue.get(after.index+1).id);
  assertEquals("vibefy://audio/abcdefghijk",after.queue.get(after.index).uri());
 }

 @Test public void neverMixAnOldPositionWithAnEditedQueue() throws Exception {
  var store=reopen();
  store.writeQueue(1,List.of(song("abcdefghijk")));
  store.save(1,0,"abcdefghijk",200,false);
  store.writeQueue(2,List.of(song("abcdefghijk"),song("bcdefghijkl")));
  assertNull(reopen().read());
  store.save(2,1,"abcdefghijk",200,false);
  assertNull(reopen().read());
  store.save(2,2,"abcdefghijk",200,false);
  assertNull(reopen().read());
 }

 @Test public void queueBeyondWebStorageWindowSurvivesProcessRestart() throws Exception {
  var queue=new ArrayList<ResumeQueue.Track>();
  for(int n=0;n<4547;n++)queue.add(song(String.format(java.util.Locale.ROOT,"%011d",n)));
  var store=reopen();
  store.writeQueue(8,queue);
  store.save(8,4501,queue.get(4501).id,80500,false);
  var result=reopen().read();
  assertEquals(4501,result.index);
  assertEquals(queue.size(),result.queue.size());
  assertEquals("00000004501",result.queue.get(result.index).id);
  store.clear();
  assertNull(reopen().read());
  assertEquals(0,folder.getRoot().list().length);
 }

 @Test public void mediaSourcesAreRebuiltFromValidatedIds() throws Exception {
  String hash="f".repeat(64);
  var local=new ResumeQueue.Track("audio:"+hash,hash,"Offline","Music","");
  var juice=song("jv:12345678-1234-1234-1234-123456789abc");
  var store=reopen();
  store.writeQueue(3,List.of(local,juice));
  store.save(3,1,juice.id,4923,false);
  var restored=reopen().read();
  assertEquals("vibefy://catalog/"+hash,restored.queue.get(0).uri());
  assertTrue(restored.queue.get(1).uri().startsWith("https://api.juicevault.xyz/music/stream/"));
  assertThrows(IllegalArgumentException.class,()->song("https://example.com/audio").uri());
  assertThrows(IllegalArgumentException.class,()->new ResumeQueue.Track("audio:"+hash,"../file","","","").uri());
 }

 @Test public void tornCursorIsRejectedInsteadOfChoosingTrackZero() throws Exception {
  var store=reopen();
  store.writeQueue(1,List.of(song("abcdefghijk")));
  store.save(1,0,"abcdefghijk",20,false);
  Files.write(folder.getRoot().toPath().resolve("resume-position"),new byte[]{0,0,0,1});
  assertThrows(IOException.class,()->reopen().read());
 }
}
