create table if not exists public.vibefy_listening_samples (
    owner text not null,
    id uuid not null,
    play_id uuid not null,
    track_id text not null,
    track text not null,
    artist text not null,
    playlist_id text not null,
    playlist text not null,
    seconds integer not null check (seconds between 1 and 60),
    primary key (owner, id)
);

alter table public.vibefy_listening_samples enable row level security;
revoke all on public.vibefy_listening_samples from public, anon, authenticated;
grant insert, select on public.vibefy_listening_samples to service_role;

create or replace function public.vibefy_listening_totals(account text)
returns jsonb language sql stable security invoker set search_path = ''
as $$
    with mine as (select * from public.vibefy_listening_samples where owner = account)
    select jsonb_build_object(
        'seconds', coalesce((select sum(seconds) from mine), 0),
        'plays', (select count(distinct play_id) from mine),
        'songs', (select count(distinct track_id) from mine),
        'track', (select max(track) || case when max(artist) <> '' then ' · ' || max(artist) else '' end
            from mine group by track_id order by count(distinct play_id) desc, sum(seconds) desc limit 1),
        'playlist', (select max(playlist) from mine where playlist_id <> ''
            group by playlist_id order by count(distinct play_id) desc, sum(seconds) desc limit 1),
        'artist', (select max(artist) from mine where artist <> ''
            group by lower(artist) order by count(distinct play_id) desc, sum(seconds) desc limit 1),
        'playlists', (select count(distinct playlist_id) from mine where playlist_id <> '')
    );
$$;

revoke execute on function public.vibefy_listening_totals(text) from public, anon, authenticated;
grant execute on function public.vibefy_listening_totals(text) to service_role;
