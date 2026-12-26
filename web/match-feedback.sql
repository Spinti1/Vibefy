-- Private, bounded feedback. Use the service role only on the API server.
create table if not exists public.vibefy_match_feedback (
 reporter text not null check(length(reporter)=64),
 title text not null check(length(title) between 1 and 300),
 artist text not null check(length(artist)<=300),
 video text not null check(video ~ '^[A-Za-z0-9_-]{11}$'),
 platform text not null check(platform in ('windows','android','web')),
 reported_at timestamptz not null default now(),
 primary key(reporter,video)
);
create index if not exists vibefy_match_by_date on public.vibefy_match_feedback(reported_at);
alter table public.vibefy_match_feedback enable row level security;
revoke all on public.vibefy_match_feedback from public,anon,authenticated;
grant select,insert,update,delete on public.vibefy_match_feedback to service_role;
create or replace function public.report_vibefy_match(p_reporter text,p_title text,p_artist text,p_video text,p_platform text)
returns boolean language plpgsql security invoker set search_path='' as $$
begin
 perform pg_advisory_xact_lock(hashtextextended('vibefy_match_feedback',0));
 delete from public.vibefy_match_feedback where reported_at<now()-interval '45 days';
 if (select count(*) from public.vibefy_match_feedback where reporter=p_reporter
     and video<>p_video and reported_at>now()-interval '1 day')>=50
    or (select count(*) from public.vibefy_match_feedback)>=25000 then return false; end if;
 insert into public.vibefy_match_feedback(reporter,title,artist,video,platform)
 values(p_reporter,p_title,p_artist,p_video,p_platform)
 on conflict(reporter,video) do update set reported_at=now(),title=excluded.title,
 artist=excluded.artist,platform=excluded.platform;
 return true;
end $$;
revoke all on function public.report_vibefy_match(text,text,text,text,text) from public,anon,authenticated;
grant execute on function public.report_vibefy_match(text,text,text,text,text) to service_role;
