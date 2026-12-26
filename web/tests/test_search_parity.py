import ast,asyncio,re,sys,unittest
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from search_quality import describe, normalize, rank_tracks, view_count
class Query:
 def __init__(self,**kw):self.default=kw.get('default')
class HTTPException(Exception):pass
class Router:
 def get(self,*a):return lambda fn:fn
 def post(self,*a):return lambda fn:fn
class SearchTests(unittest.TestCase):
 def scope(self,fail=False):
  calls=[]
  class API:
   def __init__(self,**kw):pass
   def search(self,q,filter=None,limit=40):
    calls.append((q,filter))
    if q == 'Three Days Grace Break':
     if filter == 'songs':
      return [{'resultType':'song','videoId':'3K7l8-GmkVw','title':'Break','artists':[{'name':'Three Days Grace'}],'album':{'name':'Life Starts Now'},'duration_seconds':194,'videoType':'MUSIC_VIDEO_TYPE_ATV','views':'182M'}]
     return [{'resultType':'video','videoId':'a'*11,'title':'Three Days Grace - Break','artists':[{'name':'Fan channel'}],'views':'700M'},
             {'resultType':'song','videoId':'3K7l8-GmkVw','title':'Break','artists':[{'name':'Three Days Grace'}]}]
    if fail and filter is None:raise HTTPException('primary down')
    if q in {'Three Days Grace Painkiller','Painkiller Three Days Grace'}:return [{'resultType':'video','videoId':'a'*11,'title':'Three Days Grace Painkiller cover','artists':[]},{'resultType':'song','videoId':'b'*11,'title':'Painkiller','artists':[{'name':'Three Days Grace'}]}]
    if filter == 'albums':
     return [{'resultType':'album','browseId':'MPREb_example','title':'Example album','artists':[{'name':'Example Band'}]}]
    if filter == 'playlists':
     return [{'resultType':'playlist','browseId':'VLPLexample12345','title':'Public songs','author':[{'name':'Example curator'}]},
             {'resultType':'playlist','playlistId':'PLexample12345','title':'Duplicate'},
             {'resultType':'playlist','browseId':'VLLM','title':'Unavailable system playlist'}]
    if filter=='artists':return [{'resultType':'artist','browseId':'UC'+'a'*22,'artist':'Example Band'}]
    if filter=='videos':return [{'resultType':'video','videoId':'b'*11,'title':'Exact song','artists':[]},{'resultType':'video','videoId':'a'*11,'title':'Other song','artists':[]}]
    return [{'resultType':'song','videoId':'a'*11,'title':'Other song','artists':[]},{'resultType':'artist','browseId':'UC'+'a'*22,'artist':'Example Band'},{'resultType':'artist','browseId':'https://evil','artist':'Bad'}]
  async def worker(fn):return fn()
  web=Path(__file__).resolve().parents[1]
  tree=ast.parse((web/'app.py').read_text(encoding='utf-8'));functions=[n for n in tree.body if isinstance(n,(ast.FunctionDef,ast.AsyncFunctionDef)) and n.name in ['search','track','album_art','safe_art','match_recording','find_recording','best_recording']]
  functions.extend(n for n in ast.parse((web/'services.py').read_text(encoding='utf-8')).body if isinstance(n,ast.FunctionDef) and n.name in ('recording_score', 'studio_title'))
  from urllib.parse import urlparse
  from types import SimpleNamespace
  scope={'app':Router(),'Query':Query,'RecordingMatch':object,'MatchSong':SimpleNamespace(model_fields=('title','artist','duration','primary_artist')),'HTTPException':HTTPException,'asyncio':asyncio,'re':re,'VIDEO':re.compile(r'^[A-Za-z0-9_-]{11}$'),'PLAYLIST':re.compile(r'^(?:PL|OLAK5uy_|RDCLAK5uy_|RDAMPL|RDAMVM)[A-Za-z0-9_-]{8,180}$'),'urlparse':urlparse,'YTMusic':API,'worker':worker,'cached':lambda k,t,f:f(),'describe':describe,'normalize':normalize,'rank_tracks':rank_tracks,'view_count':view_count}
  exec(compile(ast.Module(body=functions,type_ignores=[]),'search-production','exec'),scope);return scope,calls
 def test_remaster_year_does_not_change_track_identity(self):
  score=self.scope()[0]['recording_score']
  for title in ['Holy Diver','The Last In Line','Song 2']:
   track=dict(title=title,artist='Dio',duration=341)
   for label in [' - 2022 Remaster',' (2019 - Remaster)',' (Remastered 2011)']:
    other=dict(track,title=title+label)
    self.assertGreater(score(track,other),.95)
    self.assertGreater(score(other,track),.95)
   for label in [' (Live 2019 Remaster)',' - 2022 Remix',' 3']:
    self.assertEqual(score(track,dict(track,title=title+label)),0)
 def test_all_merges_clips_deduplicates_ranks_and_keeps_artists(self):
  s,c=self.scope();r=asyncio.run(s['search'](' Exact   song ','all'));self.assertEqual([t['id']for t in r['tracks']],['b'*11,'a'*11]);self.assertEqual(len(r['artists']),1);self.assertEqual(c,[('Exact song',None),('Exact song','videos')])
 def test_cover_uses_largest_album_image_even_if_a_thumbnail_or_video_frame_comes_last(self):
  choose=self.scope()[0]['album_art']
  covers=[{'url':'https://lh3.googleusercontent.com/large','width':640,'height':640},
          {'url':'https://lh3.googleusercontent.com/tiny','width':60,'height':60},
          {'url':'https://i.ytimg.com/vi/example/maxresdefault.jpg','width':1280,'height':720}]
  self.assertEqual(choose(covers),covers[0]['url'])
 def test_artist_category_has_no_playable_tracks(self):
  s,c=self.scope();r=asyncio.run(s['search']('band','artists'));self.assertEqual(r['tracks'],[]);self.assertEqual(r['artists'][0]['name'],'Example Band');self.assertEqual(c,[('band','artists')])
 def test_cover_before_larger_video_frame_and_reuse_only_matching_recording(self):
  parse=self.scope()[0]['track']
  cover='https://lh3.googleusercontent.com/record-cover'
  still='https://i.ytimg.com/vi/abcdefghijk/maxresdefault.jpg'
  row={'videoId':'a'*11,'title':'Break','artists':[{'name':'Three Days Grace'}],
       'thumbnails':[{'url':cover},{'url':still}],'album':{'name':'Life Starts Now'}}
  song=parse(row)
  clip=parse({**row,'videoId':'b'*11,'title':'Break (Official Video)','album':None,'thumbnails':[{'url':still}]})
  self.assertEqual(song['image'],cover)
  self.assertFalse(clip['image'])
  live={**clip,'id':'c'*11,'version':'Live'}
  other={**clip,'id':'d'*11,'artist':'Other Band'}
  result={t['id']:t['image'] for t in rank_tracks([clip,song,live,other],'Break')}
  self.assertEqual(result,{'a'*11:cover,'b'*11:cover,'c'*11:'','d'*11:''})
 def test_primary_failure_can_use_clip_results(self):
  s,_=self.scope(True);r=asyncio.run(s['search']('song','all'));self.assertEqual(len(r['tracks']),2)
 def test_title_plus_artist_beats_cover_title_containing_whole_query(self):
  s,_=self.scope();r=asyncio.run(s['search']('Three Days Grace Painkiller','all'));self.assertEqual(r['tracks'][0]['title'],'Painkiller')
 def test_single_category_uses_only_one_catalogue_request(self):
  s,c=self.scope();asyncio.run(s['search']('song','songs'));self.assertEqual(c,[('song','songs')])
 def test_album_and_playlist_categories_return_supported_ids_and_curator_names(self):
  s,c=self.scope()
  album=asyncio.run(s['search']('example','albums'))
  playlists=asyncio.run(s['search']('example','playlists'))
  self.assertEqual(album['albums'][0]['subtitle'],'Example Band')
  self.assertEqual(playlists['tracks'],[])
  self.assertEqual([r['id'] for r in playlists['playlists']],['PLexample12345'])
  self.assertEqual(playlists['playlists'][0]['subtitle'],'Example curator')
  self.assertEqual(c,[('example','albums'),('example','playlists')])
 def test_playlist_match_uses_actual_search_filters_for_the_public_catalogue(self):
  from types import SimpleNamespace
  s,c=self.scope()
  metadata={'title':'Painkiller','artist':'Three Days Grace','duration':0,'primary_artist':''}
  song=SimpleNamespace(**metadata,candidates=None,model_dump=lambda **kw: metadata)
  self.assertEqual(asyncio.run(s['match_recording'](song))['track']['id'],'b'*11)
  self.assertEqual(c,[('Three Days Grace Painkiller','songs')])
 def test_artist_first_miss_still_checks_the_reverse_order(self):
  from types import SimpleNamespace
  s,c=self.scope()
  original=s['YTMusic']
  class ReverseOnly(original):
   def search(self,q,filter=None,limit=35):
    if q=='Three Days Grace Painkiller':
     c.append((q,filter))
     return []
    return super().search(q,filter=filter,limit=limit)
  s['YTMusic']=ReverseOnly
  metadata=dict(title='Painkiller',artist='Three Days Grace',duration=0,primary_artist='')
  song=SimpleNamespace(**metadata,candidates=None,model_dump=lambda **kw:metadata)
  self.assertEqual(s['find_recording'](song)['id'],'b'*11)
  self.assertEqual(c,[('Three Days Grace Painkiller','songs'),('Painkiller Three Days Grace','songs')])
 def test_a_short_title_can_match_its_official_video_but_not_a_live_version(self):
  score=self.scope()[0]['recording_score']
  source={'title':'Break','artist':'Three Days Grace','duration':193}
  clip={'title':'Three Days Grace - Break (Official Video)','artist':'Three Days GraceVEVO','duration':194}
  self.assertGreater(score(source,clip),.7)
  self.assertEqual(score(source,{**clip,'title':'Three Days Grace - Break (Live)'}),0)
 def test_localized_query_and_requested_version_beat_unrelated_popularity(self):
  def row(title, artist, views, source=''):
   return dict(title=title,artist=artist,album='',views=view_count(views),version=describe(title,artist,source))
  audio=row('Cântec de seară','Formația','560K','MUSIC_VIDEO_TYPE_ATV')
  video=row('Cântec de seară (Official Video)','Formația','1.2M views')
  live=row('Cântec de seară (Live at the Arena)','Formația','2.3M views')
  other=row('Unrelated','Another artist','900M views')
  ranked=rank_tracks([other,live,video,audio],'Formatia cantec de seara')
  self.assertEqual([item['version'] for item in ranked[:3]],['Official audio','Official music video','Live'])
  self.assertEqual(rank_tracks([other,audio,video,live],'Cantec de seara live')[0]['version'],'Live')
  self.assertEqual(video['views'],1_200_000)
 def test_distinct_ids_with_the_same_title_rank_by_available_view_count(self):
  def row(id,views):
   return dict(id=id,title='Break',artist='Example Band',album='',views=views,version='Official audio')
  ranked=rank_tracks([row('a',1800),row('b',9000),row('c',None)],'Break')
  self.assertEqual([item['id'] for item in ranked],['b','a','c'])
 def test_original_album_audio_has_priority_over_popular_reupload(self):
  s,c=self.scope()
  results=asyncio.run(s['search']('Three Days Grace Break','all'))['tracks']
  top=results[0]
  self.assertEqual((top['id'],top['album'],top['version'],top['duration']),
                   ('3K7l8-GmkVw','Life Starts Now','Official audio',194))
  self.assertIsNone(top['views'])
  self.assertEqual(c.count(('Three Days Grace Break','songs')),1)
  self.assertEqual(describe('Break (Karaoke Version) [Official Audio]','Other','MUSIC_VIDEO_TYPE_ATV'),'Karaoke')
  self.assertEqual(describe('Break (Official Audio)','Fan channel',None),'Audio')
 def test_accent_and_featured_credit_variations_keep_the_same_edition(self):
  score=self.scope()[0]['recording_score']
  source={'title':'Cântec de seară (feat. Guest)','artist':'Example, Guest',
          'primary_artist':'Example','duration':201,'explicit':True}
  clip={'title':'Example & Guest – Cantec de seara (Official Video)','artist':'Label','duration':204}
  self.assertGreater(score(source,clip),.9)
  self.assertEqual(score(source,{**clip,'explicit':False}),0)
  self.assertEqual(score(source,{**clip,'title':'Example – Cantec de seara (Radio Edit)'}),0)
 def test_upload_channel_does_not_outrank_the_artist(self):
  score=self.scope()[0]['recording_score']
  song=dict(artist='Artist Name',title='First Song',duration=210)
  upload=dict(artist='Archive',title='Artist Name - First Song',duration=210)
  self.assertGreater(score(song, song), score(song,upload))
  self.assertLess(score(song,upload),.96)
  self.assertEqual(score(song,{**upload,'title':'Other Band - First Song'}),0)
if __name__=='__main__':unittest.main()
