<?php

declare(strict_types=1);

namespace Temporal\FeatureParity\Tests\Unit\Analysis;

use PHPUnit\Framework\TestCase;
use Temporal\FeatureParity\Analysis\Matcher;
use Temporal\FeatureParity\Analysis\Status;
use Temporal\FeatureParity\Language\Php;
use Temporal\FeatureParity\Source\Sdk;
use Temporal\FeatureParity\Source\TokenIndex;
use Temporal\FeatureParity\Spec\EnumValue;
use Temporal\FeatureParity\Spec\Field;
use Temporal\FeatureParity\Spec\Rpc;

final class MatcherTest extends TestCase
{
    private const SOURCE = <<<'PHP'
        <?php
        function start($client) {
            $request = new StartRequest();
            $request->setNamespace('default');
            $client->Start($request);
        }
        function terminate() {
            $request = new TerminateRequest();
            $request->setReason('done');
            return WORKFLOW_STATUS_RUNNING;
        }
        enum Mode: int {
            case FastTrack = 1;
        }
        PHP;

    public function testStatuses(): void
    {
        $items = [
            new Rpc('WorkflowService', 'Start', false),
            new Rpc('WorkflowService', 'Signal', false),
            new Field('v1.StartRequest', 'StartRequest', 'namespace', 'namespace', false),
            new Field('v1.StartRequest', 'StartRequest', 'reason', 'reason', false),
            new Field('v1.StartRequest', 'StartRequest', 'identity', 'identity', false),
            new EnumValue('v1.Status', 'Status', 'WORKFLOW_STATUS_RUNNING', ['RUNNING', 'Running'], false),
            new EnumValue('v1.Mode', 'Mode', 'MODE_FAST_TRACK', ['FAST_TRACK', 'FastTrack'], false),
            new EnumValue('v1.Mode', 'Mode', 'MODE_SLOW', ['SLOW', 'Slow'], false),
        ];

        self::assertSame(
            [
                'WorkflowService.Start' => Status::Covered,
                'WorkflowService.Signal' => Status::Missing,
                'v1.StartRequest.namespace' => Status::Covered,
                'v1.StartRequest.reason' => Status::Weak,
                'v1.StartRequest.identity' => Status::Missing,
                'v1.Status.WORKFLOW_STATUS_RUNNING' => Status::Covered,
                'v1.Mode.MODE_FAST_TRACK' => Status::Covered,
                'v1.Mode.MODE_SLOW' => Status::Missing,
            ],
            (new Matcher())->column($items, $this->sdk(false), $this->index()),
        );
    }

    public function testWorkerOnlyItemsOfEngineSdk(): void
    {
        $items = [
            new Rpc('WorkflowService', 'Start', true),
            new Rpc('WorkflowService', 'Poll', true),
            new Field('v1.StartRequest', 'StartRequest', 'reason', 'reason', true),
            new Rpc('WorkflowService', 'Signal', false),
        ];

        self::assertSame(
            [
                'WorkflowService.Start' => Status::Covered,
                'WorkflowService.Poll' => Status::Engine,
                'v1.StartRequest.reason' => Status::Engine,
                'WorkflowService.Signal' => Status::Missing,
            ],
            (new Matcher())->column($items, $this->sdk(true), $this->index()),
        );
        self::assertSame(
            Status::Missing,
            (new Matcher())->column($items, $this->sdk(false), $this->index())['WorkflowService.Poll'],
        );
    }

    private function sdk(bool $usesEngine): Sdk
    {
        return new Sdk('php', 'unused', new Php(), ['src'], [], $usesEngine);
    }

    private function index(): TokenIndex
    {
        return TokenIndex::fromSources([self::SOURCE], (new Php())->functionStart());
    }
}
