export const de = {
  title: 'Nicht alle Dateien sichtbar',
  body: 'Mit Unterordnern zeigt brausa höchstens {n} Dateien. Unter „{folder}“ liegen mehr; der Rest fehlt in der Ansicht.',
  bodyEmpty: 'Mit Unterordnern liest brausa höchstens {n} Dateien. Unter „{folder}“ liegen mehr, und unter den gelesenen passt keine zu den Filtern.',
  folderMode: 'Zum Ordnermodus wechseln',
  folderModeHint: 'Nur diesen Ordner zeigen, Unterordner als Ordner. Hier gibt es keine Grenze.',
  dropSearch: 'Suchbegriff „{q}“ entfernen',
  dropType: 'Typfilter „{type}“ entfernen',
  dropOther: 'Filter „{f}“ entfernen',
  dropHint: 'Dann sind die gelesenen Dateien wieder zu sehen.',
  keep: 'So lassen',
  stuckTitle: 'brausa hing in „{place}“',
  stuckBody: 'Dort liegen zu viele Dateien mit Unterordnern; brausa wurde neu gestartet und zeigt jetzt den Home-Ordner.',
  stuckResume: 'In „{place}“ im Ordnermodus weitermachen',
  stuckResumeHint: 'Gleiche Ansicht und Filter, aber ohne Unterordner.'
};

export const en: typeof de = {
  title: 'Not all files are shown',
  body: 'With subfolders brausa shows at most {n} files. There are more below “{folder}”; the rest is missing from the view.',
  bodyEmpty: 'With subfolders brausa reads at most {n} files. There are more below “{folder}”, and none of those read match the filters.',
  folderMode: 'Switch to folder mode',
  folderModeHint: 'Show only this folder, subfolders as folders. No limit there.',
  dropSearch: 'Remove search “{q}”',
  dropType: 'Remove kind filter “{type}”',
  dropOther: 'Remove filter “{f}”',
  dropHint: 'The files read so far show up again.',
  keep: 'Leave it',
  stuckTitle: 'brausa hung in “{place}”',
  stuckBody: 'Too many files with subfolders there; brausa was restarted and now shows the home folder.',
  stuckResume: 'Go on in “{place}” in folder mode',
  stuckResumeHint: 'Same view and filters, but without subfolders.'
};
