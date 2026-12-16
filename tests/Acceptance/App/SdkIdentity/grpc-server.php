<?php

declare(strict_types=1);

$server = new \Grpc\Server([]);
$port = $server->addHttp2Port('127.0.0.1:0');
$server->start();
echo $port, "\n";

$pendingPolls = [];
while (true) {
    $event = $server->requestCall();
    $method = \basename($event->method);
    echo \json_encode(['method' => $method, 'metadata' => $event->metadata], JSON_INVALID_UTF8_SUBSTITUTE | JSON_THROW_ON_ERROR), "\n";

    if (\str_starts_with($method, 'Poll')) {
        $pendingPolls[] = $event->call;
        continue;
    }

    $event->call->startBatch([
        \Grpc\OP_SEND_INITIAL_METADATA => [],
        \Grpc\OP_SEND_MESSAGE => ['message' => ''],
        \Grpc\OP_SEND_STATUS_FROM_SERVER => ['metadata' => [], 'code' => \Grpc\STATUS_OK, 'details' => ''],
    ]);
}
