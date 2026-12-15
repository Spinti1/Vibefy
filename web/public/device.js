'use strict';
// The presentation and player have explicit URLs on every device.
window.vibefyPhone = /iPhone|iPod|Android.*Mobile|Windows Phone/i.test(navigator.userAgent);
document.documentElement.dataset.device = window.vibefyPhone ? 'phone' : 'desktop';
// Typography can finish loading after the shell is interactive.
if(document.head){
 const fonts=document.createElement('link');
 fonts.rel='stylesheet';
 fonts.href='https://fonts.googleapis.com/css2?family=DM+Sans:wght@400;500;600;700&family=Space+Grotesk:wght@400;500;600;700&display=swap';
 document.head.append(fonts);
}
