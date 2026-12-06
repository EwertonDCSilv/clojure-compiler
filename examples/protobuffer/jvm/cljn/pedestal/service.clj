
(ns cljn.pedestal.service
  (:require [cljn.pedestal.connector :as connector]
            [cljn.io :as io]
            [clojure.string :as str])

  (:import
   [com.sun.net.httpserver
    HttpServer
    HttpHandler
    HttpExchange]

   [java.net InetSocketAddress]

   [java.util.concurrent Executors]))

;; ==========================================
;; HTTP REQUEST
;; ==========================================

(defn request-map [^HttpExchange exchange]
  {:method
   (keyword
    (str/lower-case
     (.getRequestMethod exchange)))

   :path
   (.getPath
    (.getRequestURI exchange))

   :headers
   (into {}
         (map
          (fn [[k v]]
            [(keyword (str/lower-case k))
             (str/join "," v)])
          (.entrySet
           (.getRequestHeaders exchange))))

   :body nil})

;; ==========================================
;; HTTP RESPONSE
;; ==========================================

(defn response-bytes [body]
  (cond
    (nil? body)
    (byte-array 0)

    (string? body)
    (io/string->bytes body)

    :else
    body))

(defn write-response!
  [^HttpExchange exchange response]

  (let [headers (.getResponseHeaders exchange)

        body (response-bytes
              (:body response))

        status (int (:status response))]

    (doseq [[k v] (:headers response)]
      (.set headers
            (name k)
            (str v)))

    ;; Match the native HTTP server behavior.
    ;; Keep-Alive disabled.
    (.set headers "Connection" "close")

    (.sendResponseHeaders
     exchange
     status
     (if (zero? (alength ^bytes body))
       -1
       (long (alength ^bytes body))))

    (with-open [output
                (.getResponseBody exchange)]

      (.write output ^bytes body))))

;; ==========================================
;; SERVER HANDLER
;; ==========================================

(defn create-handler [app-connector]
  (reify HttpHandler

    (handle [_ exchange]
      (try
        (let [request (request-map exchange)

              response
              (connector/dispatch
               app-connector
               request)]

          (write-response!
           exchange
           response))

        (catch Exception e
          (println "HTTP error:" (.getMessage e))

          (try
            (write-response!
             exchange
             {:status 500
              :headers {}
              :body "Internal Server Error"})

            (catch Exception _ nil)))

        (finally
          (.close ^HttpExchange exchange))))))

;; ==========================================
;; SERVER LIFECYCLE
;; ==========================================

(defn start! [app-connector options]

  (let [port
        (Integer/parseInt
         (or (System/getenv "PORT")
             (str (:port options 18081))))

        ;; SOMAXCONN on Linux, like the native listener (#344).
        backlog 4096

        address
        (InetSocketAddress.
         "127.0.0.1"
         port)

        server
        (HttpServer/create address backlog)

        ;; Only one request-processing worker.
        executor
        (Executors/newSingleThreadExecutor)

        stopped (promise)]

    (.createContext
     server
     "/"
     (create-handler app-connector))

    (.setExecutor server executor)

    (.addShutdownHook
     (Runtime/getRuntime)

     (Thread.
      (fn []
        (.stop server 0)
        (.shutdownNow executor)
        (deliver stopped true))))

    (.start server)

    (println "JVM HTTP Server started")
    (println "Actual port:" port)

    {:server server
     :executor executor
     :stopped stopped}))

(defn serve! [running]
  @(:stopped running))
