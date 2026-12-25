<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StaticWriteWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        [self::$x] = [1];
        unset(self::$a[0]);
        ['item' => [self::$a[1]]] = ['item' => [2]];
        return self::$x;
    }

    private static int $x = 0;
    private static array $a = [1];
}
