package online.usevibefy.mobile;

import java.io.*;
import java.nio.file.*;
import java.util.ArrayList;
import java.util.List;

/** Private, versioned playback checkpoint. Access only on the playback storage executor. */
final class ResumeQueue {
 static final int LIMIT = 10000;
 private static final int FORMAT = 1;
 private final Path tracks, cursor;

 ResumeQueue(File directory) {
  tracks = directory.toPath().resolve("resume-tracks");
  cursor = directory.toPath().resolve("resume-position");
 }

 static final class Track {
  final String id, audioId, title, artist, image;
  Track(String id, String audioId, String title, String artist, String image) {
   this.id=id; this.audioId=audioId; this.title=title; this.artist=artist; this.image=image;
  }
  String uri() {
   if (!audioId.isEmpty()) {
    if (!audioId.matches("[0-9a-f]{64}") || !(NativeMediaPolicy.supported(id)
        || id.equals("audio:"+audioId) || id.matches("spotify:[A-Za-z0-9]{22}")))
     throw new IllegalArgumentException("Invalid catalogue reference");
    return "vibefy://catalog/"+audioId;
   }
   return NativeMediaPolicy.uri(id);
  }
 }

 static final class Snapshot {
  final List<Track> queue;
  final int index;
  final long position;
  final boolean repeat;
  Snapshot(List<Track> queue, int index, long position, boolean repeat) {
   this.queue=queue; this.index=index; this.position=position; this.repeat=repeat;
  }
 }

 private interface Writer { void write(DataOutputStream out) throws IOException; }
 private static void replace(Path path, Writer writer) throws IOException {
  Path temp=path.resolveSibling(path.getFileName()+".tmp");
  try {
   try (var out=new DataOutputStream(new BufferedOutputStream(Files.newOutputStream(temp)))) {
    out.writeInt(FORMAT);
    writer.write(out);
   }
   Files.move(temp,path,StandardCopyOption.ATOMIC_MOVE,StandardCopyOption.REPLACE_EXISTING);
  } finally { Files.deleteIfExists(temp); }
 }

 void writeQueue(long revision, List<Track> items) throws IOException {
  if (items.isEmpty() || items.size()>LIMIT) throw new IOException("Invalid queue size");
  replace(tracks,out->{
   out.writeLong(revision);
   out.writeInt(items.size());
   for (Track t:items) {
    out.writeUTF(t.id); out.writeUTF(t.audioId); out.writeUTF(t.title);
    out.writeUTF(t.artist); out.writeUTF(t.image);
   }
  });
 }

 void save(long revision, int index, String id, long position, boolean repeat) throws IOException {
  replace(cursor,out->{
   out.writeLong(revision); out.writeInt(index); out.writeUTF(id);
   out.writeLong(Math.max(0,Math.min(position,86400000L))); out.writeBoolean(repeat);
  });
 }

 Snapshot read() throws IOException {
  if (!Files.exists(cursor) || !Files.exists(tracks)) return null;
  try (var c=new DataInputStream(new BufferedInputStream(Files.newInputStream(cursor)));
       var q=new DataInputStream(new BufferedInputStream(Files.newInputStream(tracks)))) {
   if (c.readInt()!=FORMAT || q.readInt()!=FORMAT || c.readLong()!=q.readLong()) return null;
   int index=c.readInt(), count=q.readInt();
   if (index<0 || index>=count || count>LIMIT) return null;
   String id=c.readUTF();
   long position=c.readLong();
   if (position<0 || position>86400000L) return null;
   var items=new ArrayList<Track>(count);
   for (int i=0;i<count;i++) {
    Track t=new Track(q.readUTF(),q.readUTF(),q.readUTF(),q.readUTF(),q.readUTF());
    if (t.title.length()>300 || t.artist.length()>300 || t.image.length()>2000) return null;
    items.add(t);
   }
   if (!items.get(index).id.equals(id)) return null;
   return new Snapshot(items,index,position,c.readBoolean());
  }
 }

 void clear() throws IOException {
  Files.deleteIfExists(cursor);
  Files.deleteIfExists(tracks);
  Files.deleteIfExists(cursor.resolveSibling("resume-position.tmp"));
  Files.deleteIfExists(tracks.resolveSibling("resume-tracks.tmp"));
 }
}
