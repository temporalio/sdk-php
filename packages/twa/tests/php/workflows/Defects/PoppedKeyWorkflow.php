<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PoppedKeyWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $values = [];
        $values[5] = 'x';
        \array_pop($values);
        $values[] = 'y';

        return $values;
    }
}
