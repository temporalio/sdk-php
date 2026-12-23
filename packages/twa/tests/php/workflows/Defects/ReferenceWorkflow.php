<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReferenceWorkflow
{
    #[WorkflowMethod]
    public function run(?int $code, int $number)
    {
        return [\sprintf('%d', $code), \sprintf('%d|%s', $number, $number), \sprintf('%d', null)];
    }
}
