<?php

declare(strict_types=1);

namespace App\Callables;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StoredCallablesWorkflow
{
    private $own;

    private $named;

    private $text;

    private $library;

    #[WorkflowMethod]
    public function run()
    {
        $this->own = [$this, 'next'];
        $this->named = [self::class, 'twice'];
        $this->text = 'App\Callables\StoredCallablesWorkflow::twice';
        $this->library = 'abs';

        return [($this->own)(4), ($this->named)(4), ($this->text)(5), ($this->library)(-3)];
    }

    private function next(int $value): int
    {
        return $value + 1;
    }

    private static function twice(int $value): int
    {
        return $value * 2;
    }
}
