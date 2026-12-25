<?php

declare(strict_types=1);

namespace Example\Sdk;

use Psr\Log\LogLevel;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Logged
{
    #[WorkflowMethod]
    public function run()
    {
        Workflow::getLogger()->log(LogLevel::INFO, 'done');

        return 'done';
    }
}
