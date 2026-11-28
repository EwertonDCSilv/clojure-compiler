# Pinned Pedestal protocol source

`io/pedestal/service/protocols.clj` is copied byte-for-byte from
`io.pedestal/pedestal.service:0.8.2-beta-10`. Its original copyright notice is intact;
the accompanying `epl-v10.html` contains the upstream Eclipse Public License 1.0.

- Artifact SHA-256: `ca888d3c6ab89bb2867432aa1b3081fad62c5c6d68b7ae50b516afed3e2d7e7c`.
- Source SHA-256: `4cfb5705d099107cda0e8c1508da474d4d935d3e7587bf8a712d82bd243eea20`.
- Source: [Pedestal 0.8.2-beta-10](https://github.com/pedestal/pedestal/tree/0.8.2-beta-10).
- Tracking: [#196](https://github.com/EwertonDCSilv/clojure-compiler/issues/196).

The conformance `d.pedestal.service_protocols` case preserves this complete source
as its input prefix, followed by a same-namespace call to `response-buffer-size`.
Its normal and GC-stress variants exercise the original nil extension offline.
This does not provide cross-namespace protocol identity or a complete connector.

The new issue-196 conformance cases are maintained directly; the legacy suite
generator does not own them. Update only their checksums after an intentional edit.
