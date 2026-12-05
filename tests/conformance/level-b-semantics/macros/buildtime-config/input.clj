(ns b.buildtime-config-main
  (:require [lib.config :as config]))

(config/noisy "hello")
(println :done)
