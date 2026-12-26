-- Run after match-feedback.sql. No listener identifiers or audio in this cache.
begin;
create table if not exists public.vibefy_recordings (
 k text primary key check(k ~ '^[0-9a-f]{64}$'),
 items jsonb not null check(jsonb_typeof(items)='array' and jsonb_array_length(items) between 1 and 3 and octet_length(items::text)<=8192),
 saved timestamptz not null default now()
);
create index if not exists vibefy_recordings_saved on public.vibefy_recordings(saved);
create index if not exists vibefy_match_by_song on public.vibefy_match_feedback(lower(title),lower(artist));
alter table public.vibefy_recordings enable row level security;
revoke all on public.vibefy_recordings from public,anon,authenticated;
grant select,insert,update,delete on public.vibefy_recordings to service_role;
create or replace function public.read_vibefy_recordings(k text,t text,a text)
returns jsonb language sql stable security invoker set search_path='' as $$
 select jsonb_build_object(
 'items',(select items from public.vibefy_recordings r where r.k=$1 and saved>now()-interval '14 days'),
 'avoid',coalesce((select jsonb_agg(video) from (
   select video from public.vibefy_match_feedback
   where lower(title)=lower($2) and lower(artist)=lower($3) and reported_at>now()-interval '30 days'
   group by video having count(distinct reporter)>=2 order by count(*) desc limit 12
 ) f),'[]'::jsonb));
$$;
create or replace function public.save_vibefy_recordings(k text,items jsonb)
returns boolean language plpgsql security invoker set search_path='' as $$
begin
 perform pg_advisory_xact_lock(hashtextextended('vibefy_match_pool',0));
 insert into public.vibefy_recordings values ($1,$2,now())
 on conflict on constraint vibefy_recordings_pkey do update set items=$2,saved=now();
 if (select count(*) from public.vibefy_recordings)>10000 then
   delete from public.vibefy_recordings r where r.k in
     (select x.k from public.vibefy_recordings x order by saved limit 250);
 end if;
 return true;
end $$;
revoke all on function public.read_vibefy_recordings(text,text,text),public.save_vibefy_recordings(text,jsonb) from public,anon,authenticated;
grant execute on function public.read_vibefy_recordings(text,text,text),public.save_vibefy_recordings(text,jsonb) to service_role;
commit;
