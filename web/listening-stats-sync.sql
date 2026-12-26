begin;

-- Keep pre-migration listening history undated. New web samples use UTC receipt time.
alter table public.vibefy_listening_samples add column if not exists recorded_at timestamptz;
alter table public.vibefy_listening_samples alter column recorded_at set default now();

create table if not exists public.vibefy_listening_devices (
    fingerprint text primary key check (fingerprint ~ '^[0-9a-f]{64}$'),
    owner text not null,
    snapshot jsonb not null default '{}'
);
alter table public.vibefy_listening_devices enable row level security;
revoke all on public.vibefy_listening_devices from public, anon, authenticated;
grant insert, select, update on public.vibefy_listening_devices to service_role;
create index if not exists vibefy_listening_devices_owner on public.vibefy_listening_devices(owner);

create or replace function public.vibefy_listening_totals(account text)
returns jsonb language sql stable security invoker set search_path = ''
as $$
    with samples as (
        select * from public.vibefy_listening_samples where owner = account
    ), devices as (
        select snapshot from public.vibefy_listening_devices where owner = account
    ), periods as (
        select to_char(recorded_at at time zone 'UTC', 'YYYY-MM') as month_key,
               sum(seconds)::bigint * 1000 as ms, count(distinct play_id) as plays
        from samples where recorded_at is not null group by 1
        union all
        select m.key, (m.value->>'milliseconds')::bigint, (m.value->>'plays')::bigint
        from devices cross join lateral jsonb_each(coalesce(snapshot->'months','{}')) as m
    ), monthly as (
        select month_key, sum(ms) as ms, sum(plays) as plays from periods group by month_key
    ), entries as (
        select 'tracks' as kind, track_id as key,
               max(track) || case when max(artist) <> '' then ' · ' || max(artist) else '' end as label,
               count(distinct play_id) as plays, sum(seconds)::bigint * 1000 as milliseconds
        from samples group by track_id
        union all
        select 'playlists', playlist_id, max(playlist), count(distinct play_id), sum(seconds)::bigint * 1000
        from samples where playlist_id <> '' group by playlist_id
        union all
        select 'artists', lower(artist), max(artist), count(distinct play_id), sum(seconds)::bigint * 1000
        from samples where artist <> '' group by lower(artist)
        union all
        select k.kind, e.key, e.value->>'label', (e.value->>'plays')::bigint, (e.value->>'milliseconds')::bigint
        from devices cross join (values ('tracks'), ('playlists'), ('artists')) as k(kind)
        cross join lateral jsonb_each(coalesce(snapshot->k.kind, '{}')) as e
    ), ranked as (
        select kind, key, max(label) as label, sum(plays) as plays, sum(milliseconds) as milliseconds
        from entries group by kind, key
    )
    select jsonb_build_object(
        'months', coalesce((select jsonb_object_agg(month_key,
            jsonb_build_object('milliseconds', ms, 'plays', plays)) from monthly), '{}'::jsonb),
        'seconds', coalesce((select sum(seconds) from samples), 0)
            + coalesce((select sum((snapshot->>'milliseconds')::bigint)::bigint / 1000 from devices), 0),
        'plays', (select count(distinct play_id) from samples)
            + coalesce((select sum((snapshot->>'plays')::bigint) from devices), 0),
        'songs', (select count(*) from ranked where kind = 'tracks'),
        'playlists', (select count(*) from ranked where kind = 'playlists'),
        'track', (select label from ranked where kind = 'tracks' order by plays desc, milliseconds desc, key limit 1),
        'playlist', (select label from ranked where kind = 'playlists' order by plays desc, milliseconds desc, key limit 1),
        'artist', (select label from ranked where kind = 'artists' order by plays desc, milliseconds desc, key limit 1)
    );
$$;

create or replace function public.vibefy_pair_listening_device(account text, fingerprint text)
returns boolean language plpgsql security invoker set search_path = ''
as $$
begin
    insert into public.vibefy_listening_devices (owner, fingerprint)
    values (account, fingerprint) on conflict on constraint vibefy_listening_devices_pkey do nothing;
    return exists (
        select 1 from public.vibefy_listening_devices d
        where d.fingerprint = $2 and d.owner = $1
    );
end;
$$;

create or replace function public.vibefy_sync_listening_device(fingerprint text, snapshot jsonb)
returns jsonb language plpgsql security invoker set search_path = ''
as $$
declare
    account text;
begin
    select d.owner into account from public.vibefy_listening_devices d where d.fingerprint = $1 for update;
    if not found then return null; end if;
    if $2 is not null then
        update public.vibefy_listening_devices d set snapshot =
            case when $2 ? 'months' then $2
            else $2 || jsonb_build_object('months',coalesce(d.snapshot->'months','{}')) end
        where d.fingerprint = $1
          and coalesce((d.snapshot->>'milliseconds')::bigint, 0) <= ($2->>'milliseconds')::bigint
          and coalesce((d.snapshot->>'plays')::bigint, 0) <= ($2->>'plays')::bigint;
    end if;
    return public.vibefy_listening_totals(account);
end;
$$;

revoke execute on function public.vibefy_listening_totals(text),
    public.vibefy_pair_listening_device(text, text), public.vibefy_sync_listening_device(text, jsonb)
    from public, anon, authenticated;
grant execute on function public.vibefy_listening_totals(text),
    public.vibefy_pair_listening_device(text, text), public.vibefy_sync_listening_device(text, jsonb)
    to service_role;

commit;
