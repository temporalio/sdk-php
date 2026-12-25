<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplacedCapture
{
    #[WorkflowMethod]
    public function run()
    {
        $f = fn () => time();
        $g = function () use (&$f) {
            return $f();
        };
        $f = fn () => 0;
        return $g();
    }
}
