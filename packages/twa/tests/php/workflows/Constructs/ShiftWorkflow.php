<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ShiftWorkflow
{
    #[WorkflowMethod('Shift')]
    public function run(int $value, int $count)
    {
        $moved = $value;
        $moved <<= 2;
        $moved >>= 1;

        try {
            $failed = $value << ($count - 5);
        } catch (\ArithmeticError $error) {
            $failed = $error->getMessage();
        }

        return [$value << $count, $value >> $count, $value >> 40, $moved, $failed];
    }
}
