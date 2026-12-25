<?php

declare(strict_types=1);

namespace Example\Small;

use Temporal\Activity\ActivityInterface;

#[ActivityInterface]
interface Work
{
    public function a(): void;
    public function b(): void;
    public function c(): void;
    public function d(): void;
    public function e(): void;
    public function f(): void;
    public function g(): void;
    public function h(): void;
    public function i(): void;
    public function j(): void;
    public function k(): void;
    public function l(): void;
}
