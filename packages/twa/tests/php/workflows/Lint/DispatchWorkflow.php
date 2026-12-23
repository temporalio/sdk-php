<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class DispatchBase
{
    public function values() { return [self::clock(), $this->zone()]; }
    public static function clock() { return time(); }
    private function zone() { return getenv('TZ'); }
    protected function stamp() { return hrtime(); }
}

trait ReadsParent
{
    public function fromParent() { return parent::stamp(); }
}

#[WorkflowInterface]
final class DispatchWorkflow extends DispatchBase
{
    #[WorkflowMethod]
    public function run()
    {
        $item = new class {
            public function read() { return $this->local(); }
            private function local() { return uniqid(); }
        };

        return [$this->values(), $this->fromParent(), $item->read()];
    }

    use ReadsParent;

    public static function clock() { return rand(); }
    private function zone() { return rand(); }
    private function local() { return rand(); }
}
