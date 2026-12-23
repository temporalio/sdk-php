<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class VariadicCountWorkflow
{
    #[WorkflowMethod('VariadicCount')]
    public function run()
    {
        return $this->count('a', 'b');
    }

    private function count(string ...$values)
    {
        $total = 0;
        foreach ($values as $value) {
            $total++;
        }

        return $total;
    }
}
