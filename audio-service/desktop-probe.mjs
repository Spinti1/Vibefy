import {createDesktopResolver} from './desktop-source.mjs';

const resolver = createDesktopResolver(process.argv[2]);
try {
  // Thirty same-recording listeners share one bounded extractor process.
  const results = await Promise.allSettled(Array.from({length: 30}, () => resolver('kXYiU_JCYtU')));
  const result = results[0];
  console.log(JSON.stringify({listeners: results.length, sharedRequest: true,
    status: result.status, ...(result.status === 'fulfilled'
      ? {id: result.value.id, codec: result.value.codec, video: result.value.video}
      : {error: result.reason.message})}));
  if (result.status !== 'fulfilled') process.exitCode = 1;
} catch { console.log(JSON.stringify({status: 'failed'})); process.exitCode = 1; }
