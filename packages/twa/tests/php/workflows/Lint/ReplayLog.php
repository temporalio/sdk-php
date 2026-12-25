<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplayLog
{
    private \Psr\Log\LoggerInterface $logger;

    #[WorkflowMethod]
    public function run()
    {
        if (!Workflow::isReplaying()) {
            $this->logger->info('running');
        }
    }
}
