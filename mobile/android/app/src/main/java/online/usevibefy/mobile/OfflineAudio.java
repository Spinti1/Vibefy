package online.usevibefy.mobile;

import android.content.Context;
import android.net.Uri;
import org.json.JSONObject;
import java.io.*;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.security.MessageDigest;

final class OfflineAudio {
 private static final long FILE_LIMIT=24*1024*1024;
 private static final long LIBRARY_LIMIT=512*1024*1024;
 private final File directory;
 private String origin;

 OfflineAudio(Context app){directory=new File(app.getNoBackupFilesDir(),"offline-audio");}
 static boolean valid(String hash){return hash!=null&&hash.matches("[0-9a-f]{64}");}
 private File file(String hash) throws IOException {
  if(!valid(hash))throw new IOException("Invalid recording");
  return new File(directory,hash+".mp3");
 }
 private HttpURLConnection open(String address) throws IOException {
  HttpURLConnection request=(HttpURLConnection)new URL(address).openConnection();
  request.setInstanceFollowRedirects(false);
  request.setConnectTimeout(8000);request.setReadTimeout(12000);
  return request;
 }
 private synchronized String origin() throws Exception {
  if(origin!=null)return origin;
  HttpURLConnection request=open("https://vibefy-neon.vercel.app/api/audio-catalog-config");
  try{
   if(request.getResponseCode()!=200)throw new IOException("Catalog unavailable");
   try(InputStream input=request.getInputStream()){
    ByteArrayOutputStream bytes=new ByteArrayOutputStream();
    byte[] buffer=new byte[256];int count;
    while((count=input.read(buffer))!=-1){
     if(bytes.size()+count>1024)throw new IOException("Invalid catalog configuration");
     bytes.write(buffer,0,count);
    }
    String value=new JSONObject(new String(bytes.toByteArray(),StandardCharsets.UTF_8)).optString("origin");
    if(!value.matches("https://[a-z0-9-]+\\.[a-z0-9-]+\\.workers\\.dev"))throw new IOException("Catalog unavailable");
    origin=value;
    return origin;
   }
  }finally{request.disconnect();}
 }
 Uri source(String hash) throws Exception {
  File current=file(hash);
  return current.isFile()?Uri.fromFile(current):Uri.parse(origin()+"/media/"+hash);
 }
 long size(String hash) throws IOException {
  return file(hash).length();
 }
 void remove(String hash) throws IOException {
  Files.deleteIfExists(file(hash).toPath());
 }
 // Only one bounded staging file. No caller-supplied paths or remote URLs.
 void append(String hash,long offset,long total,String encoded) throws Exception {
  File destination=file(hash);
  if(destination.isFile())return;
  if(total<=0||total>FILE_LIMIT||offset<0||offset>=total||encoded.length()>524288)throw new IOException("Invalid chunk");
  byte[] chunk=java.util.Base64.getDecoder().decode(encoded);
  if(chunk.length==0||offset+chunk.length>total)throw new IOException("Invalid length");
  if(!directory.isDirectory()&&!directory.mkdirs())throw new IOException("Storage unavailable");
  File temp=new File(directory,"local-import.tmp");
  if(offset==0){
   Files.deleteIfExists(temp.toPath());
   long used=0;
   File[] files=directory.listFiles(File::isFile);
   if(files==null)throw new IOException("Storage unavailable");
   for(File f:files)used+=f.length();
   if(used+total>LIBRARY_LIMIT)throw new IOException("Storage limit");
  }
  if(temp.length()!=offset)throw new IOException("Unexpected chunk");
  try(OutputStream out=new FileOutputStream(temp,true)){out.write(chunk);}
  if(temp.length()!=total)return;
  try{
   MessageDigest digest=MessageDigest.getInstance("SHA-256");
   try(InputStream input=new FileInputStream(temp)){
    byte[] buffer=new byte[16384];int count;
    while((count=input.read(buffer))!=-1)digest.update(buffer,0,count);
   }
   StringBuilder actual=new StringBuilder(64);
   for(byte part:digest.digest())actual.append(Character.forDigit((part>>4)&15,16)).append(Character.forDigit(part&15,16));
   if(!hash.contentEquals(actual))throw new IOException("Recording verification failed");
   Files.move(temp.toPath(),destination.toPath(),StandardCopyOption.ATOMIC_MOVE);
  }finally{Files.deleteIfExists(temp.toPath());}
 }
 void save(String hash) throws Exception {
  File destination=file(hash);
  if(destination.isFile())return;
  if(!directory.isDirectory()&&!directory.mkdirs())throw new IOException("Offline storage unavailable");
  long used=0;
  File[] files=directory.listFiles(File::isFile);
  if(files!=null)for(File file:files)used+=file.length();
  HttpURLConnection request=open(origin()+"/media/"+hash);
  File temp=new File(directory,hash+".tmp");
  try{
   long length=request.getContentLengthLong();
   String type=request.getContentType();
   if(request.getResponseCode()!=200||type==null||!type.startsWith("audio/")||length<=0||length>FILE_LIMIT||used+length>LIBRARY_LIMIT)
    throw new IOException("Offline audio exceeds the storage limit or is unavailable");
   MessageDigest digest=MessageDigest.getInstance("SHA-256");
   try(InputStream input=request.getInputStream();OutputStream output=new FileOutputStream(temp)){
    byte[] buffer=new byte[16384];long size=0;int count;
    while((count=input.read(buffer))!=-1){
     size+=count;
     if(size>length||Thread.currentThread().isInterrupted())throw new IOException("Download interrupted");
     digest.update(buffer,0,count);output.write(buffer,0,count);
    }
    if(size!=length)throw new IOException("Incomplete recording");
   }
   StringBuilder actual=new StringBuilder(64);
   for(byte part:digest.digest())actual.append(Character.forDigit((part>>4)&15,16)).append(Character.forDigit(part&15,16));
   if(!hash.contentEquals(actual))throw new IOException("Recording verification failed");
   Files.move(temp.toPath(),destination.toPath(),StandardCopyOption.ATOMIC_MOVE);
  }finally{
   request.disconnect();
   Files.deleteIfExists(temp.toPath());
  }
 }
}
