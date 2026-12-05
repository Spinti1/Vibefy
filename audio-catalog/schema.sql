begin;

create table if not exists public.vibefy_audio (
    hash text primary key check (hash ~ '^[0-9a-f]{64}$'),
    title text not null check (char_length(title) between 1 and 300),
    artist text not null check (char_length(artist) <= 300),
    rights text not null check (char_length(rights) between 1 and 500),
    size integer not null check (size between 1 and 25165824),
    created_at timestamptz not null default now()
);

create table if not exists public.vibefy_audio_sources (
    source text primary key check (
        source ~ '^(youtube:[A-Za-z0-9_-]{11}|spotify:[A-Za-z0-9]{22})$'
    ),
    hash text not null references public.vibefy_audio(hash)
);

alter table public.vibefy_audio enable row level security;
alter table public.vibefy_audio_sources enable row level security;
revoke all on public.vibefy_audio, public.vibefy_audio_sources from public, anon, authenticated;
grant select, insert on public.vibefy_audio, public.vibefy_audio_sources to service_role;

create or replace function public.vibefy_register_audio(
    p_hash text, p_title text, p_artist text, p_rights text, p_size integer, p_source text
) returns boolean
language plpgsql security invoker set search_path = ''
as $$
begin
    insert into public.vibefy_audio(hash, title, artist, rights, size)
    values (p_hash, p_title, p_artist, p_rights, p_size)
    on conflict (hash) do nothing;

    if p_source is not null then
        insert into public.vibefy_audio_sources(source, hash)
        values (p_source, p_hash)
        on conflict (source) do nothing;
        return exists (
            select from public.vibefy_audio_sources where source = p_source and hash = p_hash
        );
    end if;
    return true;
end;
$$;

revoke all on function public.vibefy_register_audio(text, text, text, text, integer, text)
    from public, anon, authenticated;
grant execute on function public.vibefy_register_audio(text, text, text, text, integer, text)
    to service_role;

commit;
