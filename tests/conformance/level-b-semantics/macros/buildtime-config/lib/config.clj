(ns lib.config)

(defmacro noisy
  "Expands to a println unless the build environment asks for quiet output; the
  configuration is read while the build expands, as Pedestal's read-config does."
  [message]
  (let [quiet (or (System/getProperty "cljn.quiet")
                  (System/getenv "CLJN_FIXTURE_QUIET_268"))]
    (when-not (when-let [flag quiet] (Boolean/valueOf flag))
      `(println ~message))))
