(ns app.main
  (:require [lib.config :as config]))

(config/noisy "hello")
(println :done)
