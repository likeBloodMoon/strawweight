// Shows whether the bar is open right now, in its own time zone.
const HOURS = { 1: [7, 17], 2: [7, 17], 3: [7, 17], 4: [7, 17], 5: [7, 19], 6: [8, 19], 0: [8, 14] };
const badge = document.querySelector('.open');
if (badge) {
  const parts = new Intl.DateTimeFormat('en-GB', { timeZone: 'Europe/Vienna', weekday: 'short', hour: 'numeric', hour12: false }).formatToParts(new Date());
  const get = (type) => parts.find((p) => p.type === type).value;
  const day = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'].indexOf(get('weekday'));
  const hour = Number(get('hour'));
  const [from, to] = HOURS[day];
  const open = hour >= from && hour < to;
  badge.dataset.open = open ? 'yes' : 'no';
  badge.textContent = open ? `Open now, until ${to}:00` : 'Closed right now';
}
