(ns e.java-interop.throwable)

;; Shapes from io.pedestal.interceptor.chain (throwable->ex-info, catch
;; Throwable), io.pedestal.http.route (catch IllegalArgumentException) and
;; clj-commons.format.exceptions (StackTraceElement readers).

(defn classify [thunk]
  (try (thunk)
       (catch IllegalArgumentException e [:iae (.getMessage e)])
       (catch clojure.lang.ExceptionInfo e [:info (ex-message e) (ex-data e)])
       (catch RuntimeException e [:runtime (.getMessage e)])
       (catch Exception e [:exception (.getMessage e)])))

(defn throwable->ex-info [t stage]
  (let [type-name (pr-str (type t))
        message (.getMessage t)]
    (ex-info (str type-name " in Interceptor :demo" (when message (str " - " message)))
             (merge {:stage stage :exception-type (keyword type-name)} (ex-data t))
             t)))

(defn -main []
  (let [cause (IllegalStateException. "inner")
        outer (RuntimeException. "outer" cause)]
    (println (.getMessage outer) (.getMessage (.getCause outer)))
    (println (nil? (.getCause cause)) (nil? (.getMessage (Exception.))))
    (println (str outer) "|" (str (Exception.)) "|" (.toString cause))
    (println (.getMessage (Exception. cause)))
    (println (type outer) (type (ex-info "m" {}))))
  (println (classify #(throw (IllegalArgumentException. "bad"))))
  (println (classify #(throw (ex-info "boom" {:k 1}))))
  (println (classify #(throw (IllegalStateException. "state"))))
  (println (classify #(throw (Exception. "plain"))))
  (println (classify #(throw (ArithmeticException. "div"))))
  (println (try (classify #(throw (Throwable. "top")))
                (catch Throwable t [:escaped (.getMessage t)])))
  (println (try (try (throw (Exception. "up"))
                     (catch IllegalArgumentException _ :wrong)
                     (finally (println "inner finally")))
                (catch Exception e [:outer (.getMessage e)])))
  (println (try (try (throw (RuntimeException. "a"))
                     (catch RuntimeException e (throw (IllegalStateException. "b" e)))
                     (finally (println "finally after rethrow")))
                (catch IllegalStateException e [(.getMessage e) (.getMessage (.getCause e))])))
  (let [root (IllegalArgumentException. "root")
        info (ex-info "wrapped" {:stage :enter} root)]
    (println (ex-message info) (ex-data info) (= root (ex-cause info)) (= root (.getCause info)))
    (println (ex-message root) (ex-data root) (ex-cause root))
    (println (.getData info)))
  (let [wrapped (throwable->ex-info (IllegalArgumentException. "no route") :enter)]
    (println (ex-message wrapped))
    (println (ex-data wrapped)))
  (let [e (StackTraceElement. "io.pedestal.Foo" "invoke" "foo.clj" 12)]
    (println (.getClassName e) (.getMethodName e) (.getFileName e) (.getLineNumber e))
    (println (str e))))

(-main)
