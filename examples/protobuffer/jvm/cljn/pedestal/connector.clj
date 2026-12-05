(ns cljn.pedestal.connector
  (:require [clojure.string :as str]))

(defn create-router-connector [routes]
  {:routes routes})

(defn path-segments [path]
  (vec
   (remove
    empty?
    (str/split path #"/"))))

(defn dispatch [connector request]
  (let [segments (path-segments
                  (:path request))

        method (:method request)

        routes (:routes connector)

        matches (filter
                 #(= segments (:segments %))
                 routes)

        route (first
               (filter
                #(= method (:method %))
                matches))]

    (cond
      route
      ((:handler route) request)

      (seq matches)
      {:status 405
       :headers {}
       :body nil}

      :else
      {:status 404
       :headers {}
       :body nil})))
