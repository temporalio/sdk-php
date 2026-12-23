<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StaticArrayChanges
{
    private static array $a = [];

    #[WorkflowMethod]
    public function run()
    {
        array_push(self::$a, 1);
        array_unshift(self::$a, 2);
        sort(self::$a);
    }
}
