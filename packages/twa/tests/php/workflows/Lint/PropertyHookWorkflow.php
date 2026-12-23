<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PropertyHookWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return [$this->stamp, $this->read()];
    }

    public int $stamp {
        get => time();
    }

    private function read(\DateTime $date = new \DateTime()): int
    {
        return $date->getTimestamp();
    }
}
