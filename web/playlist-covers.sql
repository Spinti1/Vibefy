-- Only the server can list or modify covers. One compact JPEG per account/playlist.
create table if not exists public.vibefy_covers (
  owner text not null,
  playlist text not null check(length(playlist) <= 190),
  remote text,
  unique(owner, remote),
  code text unique not null check(code ~ '^[0-9a-f]{48}$'),
  jpeg text not null check(octet_length(jpeg) <= 87384),
  primary key(owner, playlist)
);
alter table public.vibefy_covers enable row level security;
revoke all on public.vibefy_covers from public, anon, authenticated;
grant select,insert,update,delete on public.vibefy_covers to service_role;
-- Leave headroom for playlists, listening statistics and other project data.
-- Serialize quota checks across accounts, including updates via upsert.
create or replace function public.limit_vibefy_covers() returns trigger
language plpgsql set search_path = '' as $$
begin
  perform pg_advisory_xact_lock(hashtextextended('vibefy_covers:budget', 17));
  if pg_database_size(current_database()) >= 400000000
     or pg_total_relation_size('public.vibefy_covers'::regclass) >= 96000000 then
    raise exception 'Cover storage budget reached' using errcode = 'P0001';
  end if;
  if (select count(*) from public.vibefy_covers where owner=new.owner and playlist<>new.playlist) >= 200
  then raise exception 'Cover limit reached'; end if;
  return new;
end $$;
revoke execute on function public.limit_vibefy_covers() from public, anon, authenticated;
create or replace trigger limit_vibefy_covers before insert or update of jpeg on public.vibefy_covers
for each row execute function public.limit_vibefy_covers();
