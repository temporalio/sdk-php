<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ModuloWorkflow
{
    #[WorkflowMethod('Modulo')]
    public function run(int $count, int $size)
    {
        $left = $count;
        $left %= $size;

        try {
            $failed = $count % ($size - 3);
        } catch (\DivisionByZeroError $error) {
            $failed = $error->getMessage();
        }

        return [$count % 3, $count % -3, $count % $size, $left, $failed, $count % 2 === 0 ? 'even' : 'odd'];
    }
}
