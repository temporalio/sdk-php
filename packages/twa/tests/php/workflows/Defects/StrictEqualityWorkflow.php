<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StrictEqualityWorkflow
{
    #[WorkflowMethod]
    public function run(?int $number, ?string $text)
    {
        return [$number === $text, \in_array('1', [1], true), \in_array(1, [1], true), \in_array(null, [1, null], true)];
    }
}
