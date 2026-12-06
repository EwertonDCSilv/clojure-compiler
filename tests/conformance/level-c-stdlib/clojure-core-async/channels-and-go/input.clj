(ns c.clojure-core-async.channels-and-go
  (:require clojure.core.async.impl.protocols
            [clojure.core.async :as async :refer [go <! >! chan put! take! close! <!! >!!]])
  (:import (clojure.core.async.impl.protocols ReadPort)))

;; Shapes from io.pedestal.interceptor.impl (channel?, wrap-handler) and
;; io.pedestal.interceptor.chain (go-async: take! whose callback continues).
;; Every value printed here is read back on the main thread with <!!.

(let [c (chan 2)
      seen (atom [])]
  (println :buffered (put! c 1) (put! c 2))
  (take! c (fn [v] (swap! seen conj v)))
  (take! c (fn [v] (swap! seen conj v)))
  (println :taken @seen))

(let [in (chan)
      out (chan)]
  (go (loop [acc 0]
        (let [v (<! in)]
          (if (nil? v)
            (>! out acc)
            (recur (+ acc v))))))
  (doseq [x [1 2 3 4]]
    (>!! in x))
  (close! in)
  (println :sum (<!! out)))

(println :nested (<!! (go (+ 1 (<! (go 41))))))
(let [g (go :done)]
  (println :once (<!! g) (<!! g)))
(println :go-nil (<!! (go nil)))
(println :closed (let [c (chan 1)]
                   (put! c :x)
                   (close! c)
                   [(<!! c) (<!! c)]))
(println :put-closed (let [c (chan)]
                       (close! c)
                       (put! c 1)))
(println :put-nil (try (put! (chan) nil)
                       (catch IllegalArgumentException e (.getMessage e))))
(println :instance (instance? ReadPort (chan)) (instance? ReadPort (go 1)) (instance? ReadPort [1]))

(let [c (chan)
      log (atom [])]
  (go (swap! log conj [:first (<! c)])
      (when-let [v (<! c)]
        (swap! log conj [:second v]))
      (swap! log conj (if (>! c :never) :put :closed)))
  (>!! c :a)
  (>!! c :b)
  (close! c)
  (<!! (go (<! (go :flush))))
  (println :log @log))

(defn channel?
  [c]
  (instance? ReadPort c))

(defn wrap-handler
  [handler-fn]
  (fn [context]
    (let [response (-> context :request handler-fn)]
      (if (channel? response)
        (go (assoc context :response (<! response)))
        (assoc context :response response)))))

(let [sync-out ((wrap-handler (fn [req] {:status 200 :body (:uri req)})) {:request {:uri "/a"}})
      async-out ((wrap-handler (fn [req] (go {:status 202 :body (:uri req)}))) {:request {:uri "/b"}})]
  (println :sync (:response sync-out) (channel? sync-out))
  (println :async (channel? async-out) (:response (<!! async-out))))

(let [result (chan 1)
      context-channel (go {:n 1})]
  (async/take! context-channel (fn [ctx] (put! result (update ctx :n inc))))
  (println :chain (<!! result)))

(println :outside (try (<! (chan))
                       (catch Throwable e (.getMessage e))))
