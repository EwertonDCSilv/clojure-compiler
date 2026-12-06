(ns e.pedestal.interceptor-chain
  (:require [clojure.core.async :as async]
            [io.pedestal.interceptor :as interceptor]
            [io.pedestal.interceptor.chain :as chain]))

;; Differential run of the original io.pedestal.interceptor.chain (#408).

(defn tracer
  "An interceptor that records its :enter and :leave in :trace."
  [n]
  (interceptor/interceptor
   {:name n
    :enter (fn [ctx] (update ctx :trace conj [:enter n]))
    :leave (fn [ctx] (update ctx :trace conj [:leave n]))}))

(defn thrower [n]
  (interceptor/interceptor
   {:name n :enter (fn [_] (throw (ex-info (str "boom " (name n)) {:at n})))}))

(defn handler [n]
  (interceptor/interceptor
   {:name n
    :error (fn [ctx ex]
             (update ctx :trace conj [:handled n (:interceptor (ex-data ex))
                                      (:stage (ex-data ex)) (ex-message ex)]))}))

(defn summary [ctx]
  (select-keys ctx [:trace :response]))

(defn -main []
  (println (summary (chain/execute {:trace []} [(tracer ::a) (tracer ::b) (tracer ::c)])))
  (println (summary (chain/execute {:trace []} [(tracer ::a) (handler ::h) (tracer ::b) (thrower ::t) (tracer ::c)])))
  (println (try (chain/execute {:trace []} [(tracer ::a) (thrower ::t)])
                (catch Exception e [(ex-message e) (select-keys (ex-data e) [:stage :interceptor :exception-type])])))
  (println (summary (chain/execute (-> {:trace []} (chain/terminate-when #(= 2 (count (:trace %)))))
                                   [(tracer ::a) (tracer ::b) (tracer ::c)])))
  (println (summary (chain/execute {:trace []}
                                   [(tracer ::a)
                                    (interceptor/interceptor
                                     {:name ::add :enter (fn [ctx] (chain/enqueue ctx [(tracer ::late)]))})])))
  (println (map interceptor/interceptor? [(tracer ::a) {:enter identity}]))
  (prn (tracer ::a) (interceptor/map->Interceptor {:enter identity}))
  (let [done (async/chan 1)]
    (chain/execute {:trace []}
                   [(interceptor/interceptor {:name ::outer :leave (fn [ctx] (async/put! done (summary ctx)) ctx)})
                    (tracer ::a)
                    (interceptor/interceptor
                     {:name ::async
                      :enter (fn [ctx] (let [c (async/chan 1)]
                                         (async/put! c (update ctx :trace conj :async))
                                         c))})
                    (tracer ::b)])
    (println (async/<!! done))))

(-main)
