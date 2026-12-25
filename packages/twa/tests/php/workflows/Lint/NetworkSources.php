<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NetworkSources
{
    #[WorkflowMethod]
    public function run()
    {
        gethostbyname('example.com');
        gethostbynamel('example.com');
        dns_get_record('example.com');
        curl_multi_exec($handle, $running);
        socket_read($socket, 1);
        stream_socket_accept($server);
        mail('a@example.com', 's', 'm');
    }
}
