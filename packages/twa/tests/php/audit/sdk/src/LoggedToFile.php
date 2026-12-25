<?php

declare(strict_types=1);

namespace Example\Sdk;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LoggedToFile
{
    #[WorkflowMethod]
    public function run()
    {
        $logger = new FileLogger();
        $logger->info('done');

        return 'done';
    }
}
