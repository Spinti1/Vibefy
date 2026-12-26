-- Read with the project administrator role. No account identifiers in output.
select video, title, artist, count(distinct reporter) as listeners,
       array_agg(distinct platform) as platforms, max(reported_at) as latest
from public.vibefy_match_feedback
where reported_at >= now() - interval '7 days'
group by video,title,artist order by listeners desc, latest desc;
