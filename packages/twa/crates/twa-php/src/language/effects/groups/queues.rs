use super::super::class::{CLOCK, Class::NotKnown, ENVIRONMENT, INPUT, PURE, RANDOM, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["amqp", "gearman", "mqseries", "rdkafka", "zmq"],
    functions: Rows {
        other: Some(INPUT),
        rows: &[
            (
                PURE,
                &[
                    "amqpbasicproperties::*",
                    "amqpdecimal::*",
                    "amqpenvelope::*",
                    "amqpenvelopeexception::*",
                    "amqptimestamp::*",
                    "gearman_verbose_name",
                    "mqseries_strerror",
                    "rd_kafka_err2name",
                    "rd_kafka_err2str",
                    "rd_kafka_errno2err",
                    "rd_kafka_get_err_descs",
                    "rd_kafka_offset_tail",
                    "rdkafka\\conf::*",
                    "rdkafka\\kafkaerrorexception::*",
                    "rdkafka\\message::*",
                    "rdkafka\\metadata::*",
                    "rdkafka\\metadata\\*",
                    "rdkafka\\topic::*",
                    "rdkafka\\topicconf::*",
                    "rdkafka\\topicpartition::*",
                    "zmq::z85decode",
                    "zmq::z85encode",
                ],
            ),
            (CLOCK, &["zmq::clock"]),
            (RANDOM, &["zmq::curvekeypair"]),
            (ENVIRONMENT, &["gearman_bugreport", "gearman_version", "rd_kafka_thread_cnt"]),
            (SHARED_STATE, &["rd_kafka_errno"]),
            (NotKnown("the class of the object decides"), &["amqpvalue::toamqpvalue"]),
        ],
    },
    constants: Rows {
        other: Some(PURE),
        rows: &[(ENVIRONMENT, &["AMQP_EXTENSION_VERSION*", "AMQP_OS_SOCKET_TIMEOUT_ERRNO", "RD_KAFKA_BUILD_VERSION", "RD_KAFKA_VERSION", "ZMQ::LIBZMQ_*"])],
    },
};
