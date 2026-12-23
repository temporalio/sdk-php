<?php

declare(strict_types=1);

namespace Example\Variadic;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Gate
{
    private int $count = 0;

    #[WorkflowMethod]
    public function run(int ...$values)
    {
        if (is_array($values)) {
            $this->count = 'bad';
        }

        return 7;
    }
}
