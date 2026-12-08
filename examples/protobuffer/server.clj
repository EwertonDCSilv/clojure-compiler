
;; Protobuf UI example, loaded as a script on native or JVM with cljn.* providers.
;; PORT selects the listener; invalid text throws NumberFormatException and
;; listener failures use the provider's I/O error contract.
(ns native-ui.server
  (:require [cljn.io :as io]
            [cljn.pedestal.connector :as connector]
            [cljn.pedestal.service :as service]))

;; ==========================================
;; PROTOBUF ENCODER
;; ==========================================

(defn varint [n]
  (loop [value n
         result []]
    (if (< value 128)
      (conj result value)
      (recur
       (quot value 128)
       (conj result (+ 128 (mod value 128)))))))

(defn append-bytes [a b]
  (reduce
   (fn [acc value]
     (conj acc value))
   a
   b))

(defn encode-message [field data]
  (append-bytes
   (append-bytes
    (varint (+ (* field 8) 2))
    (varint (count data)))
   data))

(defn encode-string [field value]
  (if (nil? value)
    []
    (encode-message
     field
     (io/bytes->vector
      (io/string->bytes value)))))

(defn encode-uint [field value]
  (if (nil? value)
    []
    (append-bytes
     (varint (* field 8))
     (varint value))))

;; ==========================================
;; RECURSIVE WIDGET ENCODER
;; ==========================================

(defn encode-node [node]
  (let [fields
        [(encode-uint 1 (get node :kind))
         (encode-string 2 (get node :text))
         (encode-uint 3 (get node :color))
         (encode-uint 4 (get node :background))
         (encode-uint 5 (get node :font-size))
         (encode-uint 6 (get node :padding))
         (encode-uint 8 (get node :action))
         (encode-uint 9 (get node :spacing))
         (encode-uint 10 (get node :radius))]

        prefix
        (reduce append-bytes [] fields)]

    (reduce
     (fn [acc child]
       (append-bytes
        acc
        (encode-message 7 (encode-node child))))
     prefix
     (get node :children []))))

(defn encode-screen [screen]
  (io/bytes
   (reduce
    append-bytes
    []
    [(encode-string 1 (get screen :id))
     (encode-uint 2 (get screen :version))
     (encode-string 3 (get screen :title))
     (encode-message 4 (encode-node (get screen :root)))
     (encode-uint 5 (get screen :background))
     (encode-uint 6 (get screen :app-bar))
     (encode-uint 7 (get screen :max-width))])))

;; ==========================================
;; WIDGET TYPES
;; Compatible with widgets.proto
;; ==========================================

(def column-kind 1)
(def row-kind 2)
(def text-kind 3)
(def card-kind 4)
(def button-kind 5)
(def spacer-kind 6)
(def center-kind 7)

;; ==========================================
;; UI ACTIONS
;; ==========================================

(def reload-action 1)
(def home-action 2)
(def details-action 3)

;; ==========================================
;; DESIGN SYSTEM
;; Unsigned ARGB colors
;; ==========================================

(def purple   4286712529)
(def canvas   4294374648)
(def ink      4280292139)
(def muted    4284569450)
(def white    4294967295)
(def lavender 4293515514)
(def green    4279657780)
(def mint     4292672743)

;; ==========================================
;; HOME SCREEN
;; ==========================================

(def home-screen
  {:id "home"
   :version 2
   :title "Native Clojure"
   :background canvas
   :app-bar purple
   :max-width 880

   :root
   {:kind column-kind
    :spacing 20
    :padding 28

    :children

    [{:kind text-kind
      :text "Server-driven UI"
      :font-size 38
      :color ink}

     {:kind text-kind
      :text "Esta interface foi definida pelo backend Clojure e renderizada pelo Flutter."
      :font-size 18
      :color muted}

     ;; CONNECTION STATUS CARD

     {:kind card-kind
      :background mint
      :padding 18
      :radius 18
      :spacing 8

      :children

      [{:kind text-kind
        :text "Conectado ao runtime nativo"
        :font-size 20
        :color green}

       {:kind text-kind
        :text "HTTP + Protocol Buffers | Sem JVM"
        :font-size 14
        :color green}]}

     ;; MAIN CONTENT CARD

     {:kind card-kind
      :background white
      :padding 24
      :radius 20
      :spacing 12

      :children

      [{:kind text-kind
        :text "Hello from Native Clojure!"
        :font-size 28
        :color purple}

       {:kind text-kind
        :text "Componentes, textos, cores e acoes chegam em uma arvore binaria."
        :font-size 17
        :color ink}

       ;; BUTTON ROW

       {:kind row-kind
        :spacing 12

        :children

        [{:kind button-kind
          :text "Ver arquitetura"
          :background purple
          :color white
          :action details-action}

         {:kind button-kind
          :text "Recarregar"
          :background lavender
          :color ink
          :action reload-action}]}]}]}})

;; ==========================================
;; DETAILS SCREEN
;; ==========================================

(def details-screen
  {:id "details"
   :version 2
   :title "Native Runtime"
   :background canvas
   :app-bar purple
   :max-width 880

   :root
   {:kind column-kind
    :spacing 20
    :padding 28

    :children

    [{:kind text-kind
      :text "Arquitetura nativa"
      :font-size 36
      :color ink}

     {:kind card-kind
      :background white
      :padding 24
      :radius 20
      :spacing 12

      :children

      [{:kind text-kind
        :text "Clojure -> Cranelift -> Codigo de maquina"
        :font-size 23
        :color purple}

       {:kind text-kind
        :text "Runtime C, HTTP nativo e garbage collector proprio."
        :font-size 17
        :color ink}

       {:kind text-kind
        :text "O Flutter recebe dados tipados, nao codigo Dart."
        :font-size 17
        :color muted}]}

     {:kind button-kind
      :text "Voltar para Home"
      :background purple
      :color white
      :action home-action}]}})

;; ==========================================
;; HTTP RESPONSE
;; ==========================================

(defn screen-response [screen]
  {:status 200

   :headers
   {:content-type "application/x-protobuf"
    :access-control-allow-origin "*"
    :cache-control "no-store"
    :x-content-type-options "nosniff"}

   :body (encode-screen screen)})

;; ==========================================
;; PRE-COMPUTED PROTOBUF PAYLOADS
;; Serialize static screens only once
;; ==========================================

(def home-response
  (screen-response home-screen))

(def details-response
  (screen-response details-screen))

;; ==========================================
;; HTTP HANDLERS
;; ==========================================

(defn home-handler [_request]
  home-response)

(defn details-handler [_request]
  details-response)

(defn health-handler [_request]
  {:status 200
   :headers
   {:content-type "text/plain"
    :access-control-allow-origin "*"}
   :body "OK"})

;; ==========================================
;; ROUTES
;; ==========================================

(def routes
  [{:segments ["v2" "screen"]
    :method :get
    :name :home
    :handler home-handler}

   {:segments ["v2" "screen" "details"]
    :method :get
    :name :details
    :handler details-handler}

   {:segments ["health"]
    :method :get
    :name :health
    :handler health-handler}])

;; ==========================================
;; NATIVE SERVER
;; ==========================================

(defn -main
  "Eagerly starts the blocking HTTP server with no arguments.
  PORT is parsed as a decimal integer, defaulting to 18081; malformed text throws
  NumberFormatException. Native and JVM providers serve the same screen bytes."
  []
  (let [port (Integer/parseInt (or (System/getenv "PORT") "18081"))
        server
        (service/start!
         (connector/create-router-connector routes)
         {:port port})]

    (println "=================================")
    (println "Native UI Server V2")
    (println "Runtime: Clojure Native")
    (println "Protocol: Protocol Buffers")
    (println "Port:" port)
    (println "=================================")
    (println "GET /health")
    (println "GET /v2/screen")
    (println "GET /v2/screen/details")
    (println "=================================")

    (flush)

    (service/serve! server)))

(-main)
