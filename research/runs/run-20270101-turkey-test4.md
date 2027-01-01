---
id: run-20270101-turkey-test4
date: 2027-01-01
title: Turkey slice with record-90 state except ALC enters the world but no turkey is visible
result: inconclusive
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: ebca85f86f631d978ab25f2a174367c4391401fabc75a8b186dbec231aa60a3a
folder: .azoth/logs/runs/run-20270101-turkey-test4
findings: [finding-2027-01-01-mob-body-slice-and-state]
---

## Question

Does the turkey slice render with GdeMetadata plus the record-90 fragments except the player ALC?

## Setup

- Temporary server: turkey GDE GUID; template kept 15 record-90 types (all except ALC type 11); fresh kit copy; A entered, B not started.
- Screenshot saved as `turkey.png` in the run folder.

## Result

- A entered the world and stayed; no crash. No turkey was visible in the spawn screenshot.
- The server's `RemoteActorTemplate::render` still required an ALC fragment (`MissingMovement`), so it rejected every custom update and the client received no custom record; the run is inconclusive for the state question.

## Not tested

- B; client entity memory; position of the GDE entity.
