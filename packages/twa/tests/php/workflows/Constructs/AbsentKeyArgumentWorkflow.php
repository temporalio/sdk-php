<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbsentKeyArgumentWorkflow
{
    #[WorkflowMethod('AbsentKeyArgument')]
    public function run()
    {
        $sizes = [3];

        return $this->twice($sizes[1]);
    }

    private function twice(int $size): int
    {
        return 2 * $size;
    }
}
