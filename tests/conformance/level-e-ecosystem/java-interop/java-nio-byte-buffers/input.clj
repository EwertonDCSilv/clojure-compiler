(ns e.java-interop.java-nio-byte-buffers
  (:import (java.io ByteArrayInputStream ByteArrayOutputStream InputStream
                    OutputStreamWriter)
           (java.nio ByteBuffer)
           (java.nio.channels Channels ReadableByteChannel)))

;; Shape of io.pedestal.service.impl: a ByteBuffer copied through a channel over
;; a ByteArrayOutputStream, and a readable channel turned back into a stream.
(defn byte-buffer->input-stream
  ^InputStream [^ByteBuffer bb]
  (with-open [bos     (ByteArrayOutputStream. (.capacity bb))
              channel (Channels/newChannel bos)]
    (.write channel bb)
    (-> bos .toByteArray ByteArrayInputStream.)))

(defn byte-channel->input-stream
  ^InputStream [^ReadableByteChannel channel]
  (Channels/newInputStream channel))

(defn utf-8-bytes [text]
  (let [bos (ByteArrayOutputStream.)]
    (with-open [w (OutputStreamWriter. bos)] (.write w text))
    (.toByteArray bos)))

(defn read-all [^InputStream in]
  (loop [acc []]
    (let [b (.read in)]
      (if (= b -1) acc (recur (conj acc b))))))

(let [bb (ByteBuffer/wrap (utf-8-bytes "olá"))]
  (prn (.capacity bb) (.position bb) (.limit bb) (.remaining bb) (.hasRemaining bb))
  (prn (read-all (byte-buffer->input-stream bb)))
  (prn (.position bb) (.remaining bb) (.hasRemaining bb))
  (prn (read-all (byte-buffer->input-stream bb))))

(let [empty (ByteBuffer/allocate 3)]
  (prn (.capacity empty) (.remaining empty) (read-all (byte-buffer->input-stream empty))))

(prn (read-all (byte-channel->input-stream
                (Channels/newChannel (ByteArrayInputStream. (utf-8-bytes "ok"))))))
(prn (instance? ByteBuffer (ByteBuffer/allocate 1))
     (instance? ReadableByteChannel (Channels/newChannel (ByteArrayInputStream. (utf-8-bytes ""))))
     (instance? InputStream (byte-channel->input-stream
                             (Channels/newChannel (ByteArrayInputStream. (utf-8-bytes ""))))))
(prn (try (ByteBuffer/allocate -1) (catch IllegalArgumentException e :negative)))
