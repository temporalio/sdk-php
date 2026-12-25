use super::row::{Row, row};

pub const ROWS: &[Row] = &[
    row("curl_*").except(
        "curl_escape curl_unescape curl_file_create curl_strerror curl_multi_strerror \
         curl_share_strerror",
    ),
    row("fsockopen pfsockopen stream_socket_* get_headers mail mb_send_mail"),
    row("socket_*").except(
        "socket_strerror socket_last_error socket_clear_error socket_cmsg_space \
         socket_get_status socket_set_blocking socket_set_timeout",
    ),
    row("gethostbyname gethostbynamel gethostbyaddr"),
    row("checkdnsrr dns_check_record dns_get_mx dns_get_record getmxrr"),
    row("ftp_* yaml_parse_url"),
    row("SoapClient::__construct SoapClient::__call SoapClient::__soapCall"),
    row("SoapClient::__doRequest SoapServer::__construct SoapServer::handle"),
    row("Grpc\\Call::* Grpc\\Channel::* Grpc\\Server::*"),
    row("OAuth::fetch OAuth::getAccessToken OAuth::getRequestToken"),
    row("AMQPConnection::* AMQPChannel::* AMQPExchange::* AMQPQueue::*"),
    row("RdKafka::* RdKafka\\Consumer::* RdKafka\\ConsumerTopic::* RdKafka\\KafkaConsumer::*"),
    row("RdKafka\\KafkaConsumerTopic::* RdKafka\\Producer::* RdKafka\\ProducerTopic::*"),
    row("RdKafka\\Queue::*"),
    row("gearman_*").except("gearman_bugreport gearman_verbose_name gearman_version"),
    row("GearmanClient::* GearmanJob::* GearmanTask::* GearmanWorker::*"),
    row("mqseries_*").except("mqseries_strerror"),
    row("ZMQContext::* ZMQDevice::* ZMQPoll::* ZMQSocket::*"),
    row("Zookeeper::* Yar_Client::* Yar_Concurrent_Client::* Yar_Server::*"),
    row("ldap_*").except(
        "ldap_escape ldap_dn2ufn ldap_explode_dn ldap_err2str ldap_8859_to_t61 ldap_t61_to_8859",
    ),
    row("snmp2_* snmp3_* snmpget snmpgetnext snmprealwalk snmpset snmpwalk snmpwalkoid"),
    row("SNMP::* radius_* svn_* Svn::*"),
    row("ZendAPI_Queue::* ZendAPI_Job::addJobToQueue"),
    row("Swoole\\Client::* Swoole\\Connection\\Iterator::* Swoole\\Coroutine\\Client::*"),
    row("Swoole\\Coroutine\\Http2\\Client::* Swoole\\Coroutine\\Http\\Client::*"),
    row("Swoole\\Coroutine\\Http\\Server::* Swoole\\Coroutine\\Socket::*"),
    row("Swoole\\Http\\Response::* Swoole\\Redis\\Server::* Swoole\\Server::*"),
    row("Swoole\\Server\\Port::* Swoole\\Server\\Task::* Swoole\\WebSocket\\Server::*"),
    row("uv_*").except("uv_err_name uv_strerror uv_ip4_addr uv_ip4_name uv_ip6_addr uv_ip6_name"),
];
