<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NamedDateWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return [
            new \datetime(),
            new \DateTimeImmutable(datetime: 'now'),
            new \DateTime(datetime: '2020-01-01T00:00:00Z'),
        ];
    }
}
