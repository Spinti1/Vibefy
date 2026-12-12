begin;
create table if not exists public.vibefy_taste (
 owner text primary key, prefs jsonb not null default '{}', rev bigint not null default 0,
 month date, bytes_sent bigint not null default 0
);
create table if not exists public.vibefy_plays (
 owner text references public.vibefy_taste on delete cascade, id uuid, data jsonb not null,
 started timestamptz not null default now(), primary key(owner,id)
);
create index if not exists vibefy_plays_time on public.vibefy_plays(started);
create table if not exists public.vibefy_affinity (
 owner text references public.vibefy_taste on delete cascade, song text, data jsonb,
 touched timestamptz default now(), primary key(owner,song)
);
create table if not exists public.vibefy_mixes (
 owner text primary key references public.vibefy_taste on delete cascade, data jsonb,
 refreshed timestamptz
);
do $$
declare t text;
begin
 foreach t in array array['vibefy_taste','vibefy_plays','vibefy_affinity','vibefy_mixes'] loop
  execute format('alter table public.%I enable row level security',t);
  execute format('revoke all on public.%I from public,anon,authenticated',t);
 end loop;
end $$;

create or replace function public.vibefy_taste_sync(account text, cmd text, payload jsonb)
returns jsonb language plpgsql security invoker set search_path=public,pg_temp as $$
declare p vibefy_taste; e jsonb; outbox jsonb; k text; cur date:=date_trunc('month',now())::date;
begin
 if account is null or length(account)<1 then raise exception 'Missing account'; end if;
 if cmd='reset' then
  delete from vibefy_taste where owner=account;
  return '{}'::jsonb;
 end if;
 insert into vibefy_taste(owner) values(account) on conflict do nothing;
 select * into p from vibefy_taste where owner=account for update;
 if cmd='prefs' then
  update vibefy_taste set prefs=payload,rev=rev+1 where owner=account returning * into p;
  delete from vibefy_mixes where owner=account;
 end if;
 if cmd='exclude' then
  delete from vibefy_plays where owner=account and id=(payload->>'id')::uuid;
  delete from vibefy_mixes where owner=account;
  update vibefy_taste set rev=rev+1 where owner=account;
  return '{}';
 end if;
 if coalesce((p.prefs->>'disabled')::boolean,false) then return jsonb_build_object('prefs',p.prefs); end if;
 if pg_database_size(current_database())>420000000 or (p.month=cur and p.bytes_sent>60000000)
 then return '{"limited":true}'; end if;
 if cmd='events' then

  for e in select value from jsonb_array_elements(payload) loop
   k:=e->>'kind';
   if k<>'hide' and coalesce((p.prefs->>'private')::boolean,false) then continue; end if;
   if k='listen' then
    insert into vibefy_plays(owner,id,data) values(account,(e->>'id')::uuid,e)
    on conflict(owner,id) do update set data=excluded.data
    where (excluded.data->>'seconds')::numeric >= (vibefy_plays.data->>'seconds')::numeric
    and not (vibefy_plays.data->>'skip')::boolean;
   else
    insert into vibefy_affinity(owner,song,data) values(account,e->>'song',jsonb_build_object(k,e->'value','track',e))
    on conflict(owner,song) do update set data=vibefy_affinity.data||excluded.data,touched=now();
   end if;
  end loop;
  update vibefy_taste set rev=rev+1 where owner=account;
  return '{}';
 end if;
 if cmd='read' and exists(select from vibefy_mixes where owner=account and refreshed>now()-interval '6 hours' and (data->>'rev')::bigint=p.rev and refreshed::date=current_date) then
  select jsonb_build_object('prefs',p.prefs,'rev',p.rev,'ready',true,'cache',data,
    'events',(select jsonb_agg(data order by started desc) from (select data,started from vibefy_plays where owner=account order by started desc limit 12) recent))
    into outbox from vibefy_mixes where owner=account;
  update vibefy_taste set month=cur,bytes_sent=(case when month=cur then bytes_sent else 0 end)+octet_length(outbox::text) where owner=account;
  return outbox;
 end if;
 if cmd='cache' then
  if (payload->>'rev')::bigint=p.rev and octet_length(payload::text)<400000 then
   insert into vibefy_mixes values(account,payload,now()) on conflict(owner) do update set data=excluded.data,refreshed=now();
  end if;
  return '{}';
 end if;
 insert into vibefy_affinity(owner,song,data)
 select account,data->>'song',jsonb_build_object('track', (jsonb_agg(data - 'id' - 'seconds' - 'position' - 'skip' - 'search' order by started desc))->0,'count',count(*))
 from vibefy_plays where owner=account and started<now()-interval '30 days' and (data->>'seconds')::int>=30 group by data->>'song'
 on conflict(owner,song) do update set data=jsonb_set(vibefy_affinity.data,'{count}',to_jsonb(coalesce((vibefy_affinity.data->>'count')::int,0)+(excluded.data->>'count')::int));
 delete from vibefy_plays where owner=account and started<now()-interval '30 days';
 delete from vibefy_plays where owner=account and id in (select id from vibefy_plays where owner=account order by started desc offset 3000);
 delete from vibefy_affinity where owner=account and song in (select song from vibefy_affinity where owner=account order by touched desc offset 1500);
 select jsonb_build_object('prefs',p.prefs,'rev',p.rev,'cache',m.data,
 'events',(select jsonb_agg(data||jsonb_build_object('age',extract(epoch from now()-started)/86400) order by started desc)
 from (select data,started from vibefy_plays where owner=account order by started desc limit 3000) recent),
 'signals',(select jsonb_agg(data) from vibefy_affinity where owner=account))
 into outbox from (select 1) dummy left join vibefy_mixes m on m.owner=account;
 update vibefy_taste set month=cur,bytes_sent=(case when month=cur then bytes_sent else 0 end)+octet_length(outbox::text) where owner=account;
 return outbox;
end $$;
revoke all on function public.vibefy_taste_sync(text,text,jsonb) from public,anon,authenticated;
grant execute on function public.vibefy_taste_sync(text,text,jsonb) to service_role;
grant select,insert,update,delete on public.vibefy_taste,public.vibefy_plays,public.vibefy_affinity,public.vibefy_mixes to service_role;
commit;
